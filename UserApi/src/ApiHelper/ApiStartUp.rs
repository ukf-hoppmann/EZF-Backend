/// Initializes and configures the Rocket REST API server with routes, OpenAPI documentation, and optional Swagger UI.
///
/// This module handles the complete setup of the API including:
/// - Loading and registering plugin routes from the plugin catalog
/// - Generating OpenAPI specifications with static and dynamic endpoint documentation
/// - Configuring Swagger UI when enabled
/// - Setting up CORS fairings and authentication endpoints
/// - Managing the API server lifecycle in a dedicated thread
///
/// # Key Functions
///
/// - `prepareRocketRoutes`: Aggregates routes from the core API and plugins, extends OpenAPI specs
/// - `preapreRocketRestApi`: Builds the Rocket application with mounted routes and optional Swagger UI
/// - `startApi`: Spawns the API server in a new thread with plugin loading and configuration
/// - `normalize_base_path`: Standardizes base path format for consistency
/// - `join_api_path`: Safely joins base path with child paths
/// - `extend_static_openapi`: Enriches OpenAPI specification with static endpoint metadata
/// - `addFairings`: Applies middleware fairings (e.g., CORS) to the API
///
/// # Configuration
///
/// Runtime API state is injected through `AppState`, which owns configuration, authentication,
/// sessions, and infrastructure services for the request lifecycle.
///
/// # Routing Structure
///
/// - Authentication endpoints (`/login`, `/logout`, `/isAuthenticated`, etc.) mounted at root
/// - Plugin-provided routes mounted at the configured base URL extension
/// - OpenAPI documentation and Swagger UI (if enabled) mounted at `{base_url_extension}/docs`
/// - CORS pre-flight options handler at `/`
use super::ApiFairings::ApiCors;
use crate::RestApi::query::{
    mark_query_parameters_as_multiline,
    set_static_get_query_parameter_description,
};
use crate::RestApi::{ StaticApi, DynamicApi::PluginRouteFactory };
use PluginContracts::ApiContract::{ PluginCatalog, PluginHttpMethod };
use PluginHost::Factory::{ self, PluginLoadPolicy, PluginManagerError, PluginRuntimeConfig };
use rocket::{ routes, Build, Config, Orbit, Rocket, Route, fairing::{ Fairing, Info, Kind } };
use rocket_okapi::okapi::openapi3::{ OpenApi, Server };
use rocket_okapi::{ get_openapi_route, openapi_get_routes_spec };
use rocket_okapi::settings::OpenApiSettings;
use rocket_okapi::swagger_ui::{ make_swagger_ui, SwaggerUIConfig };

use crate::ApiHelper::AppState::AppState;
use std::{ collections::HashMap, fmt, thread };

pub const REQUIRED_API_ENDPOINTS: &[(PluginHttpMethod, &str)] = &[
    (PluginHttpMethod::Get, "/getProcessListById"),
    (PluginHttpMethod::Get, "/getProcessById"),
    (PluginHttpMethod::Get, "/getFormById"),
    (PluginHttpMethod::Get, "/getRecursiveFormById"),
    (PluginHttpMethod::Get, "/getFieldExtension"),
    (PluginHttpMethod::Get, "/getViewByProcessIdRowCount"),
    (PluginHttpMethod::Get, "/getViewByProcessId"),
    (PluginHttpMethod::Post, "/exportDataset"),
    (PluginHttpMethod::Post, "/importDataset"),
    (PluginHttpMethod::Post, "/persistProcessTemplate"),
    (PluginHttpMethod::Post, "/persistProcessForm"),
    (PluginHttpMethod::Post, "/persistRecursiveProcessForm"),
    (PluginHttpMethod::Get, "/getSnvCache"),
    (PluginHttpMethod::Post, "/filterSnvData"),
    (PluginHttpMethod::Post, "/loadSnvData"),
];

pub fn missing_required_api_endpoints(catalog: &PluginCatalog) -> Vec<String> {
    REQUIRED_API_ENDPOINTS.iter()
        .filter_map(|(method, path)| {
            catalog
                .plugin_for_endpoint(*method, path)
                .is_none()
                .then(|| format!("{} {}", method, path))
        })
        .collect()
}

pub fn required_api_plugin_names(catalog: &PluginCatalog) -> Vec<String> {
    let mut names = REQUIRED_API_ENDPOINTS.iter()
        .filter_map(|(method, path)|
            catalog.plugin_for_endpoint(*method, path).map(ToOwned::to_owned)
        )
        .collect::<Vec<_>>();
    names.sort_by_key(|name| name.to_ascii_lowercase());
    names.dedup_by(|left, right| left.eq_ignore_ascii_case(right));
    names
}

#[derive(Debug)]
pub enum ApiStartupError {
    Plugin(PluginManagerError),
    PluginReadiness(String),
    RoutePreparation(String),
}

impl fmt::Display for ApiStartupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Plugin(error) => write!(f, "Plugin startup failed: {error}"),
            Self::PluginReadiness(error) => write!(f, "Plugin readiness check failed: {error}"),
            Self::RoutePreparation(error) => write!(f, "Route preparation failed: {error}"),
        }
    }
}

impl std::error::Error for ApiStartupError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Plugin(error) => Some(error),
            Self::PluginReadiness(_) | Self::RoutePreparation(_) => None,
        }
    }
}

fn normalize_base_path(path: &str) -> String {
    let trimmed = path.trim();

    if trimmed.is_empty() || trimmed == "/" {
        "/".to_owned()
    } else {
        format!("/{}", trimmed.trim_matches('/'))
    }
}

fn join_api_path(base_path: &str, child: &str) -> String {
    let base = normalize_base_path(base_path);
    let child = child.trim_matches('/');

    if base == "/" {
        format!("/{child}")
    } else {
        format!("{base}/{child}")
    }
}

fn extend_static_openapi(spec: &mut OpenApi) -> Result<(), String> {
    let operation = spec.paths
        .get_mut("/getTableRowCount")
        .and_then(|path_item| path_item.get.as_mut())
        .ok_or_else(|| { "OpenAPI operation GET /getTableRowCount is missing".to_owned() })?;
    operation.summary = Some("Load row count of table".to_owned());
    set_static_get_query_parameter_description(
        spec,
        "/getTableRowCount",
        "query",
        "Query: table={tablename}[&filter=<base64 encoded filter JSON>]"
    )?;

    let operation = spec.paths
        .get_mut("/getPatientList")
        .and_then(|path_item| path_item.get.as_mut())
        .ok_or_else(|| { "OpenAPI operation GET /getPatientList is missing".to_owned() })?;
    operation.summary = Some("Load patient list".into());
    set_static_get_query_parameter_description(
        spec,
        "/getPatientList",
        "query",
        "Query: table={tablename}[&filter=<base64 encoded filter JSON>]"
    )?;

    let operation = spec.paths
        .get_mut("/persistPatient")
        .and_then(|path_item| path_item.post.as_mut())
        .ok_or_else(|| { "OpenAPI operation POST /persistPatient is missing".to_owned() })?;
    operation.summary = Some("Save patient".into());

    let operation = spec.paths
        .get_mut("/persistLogFromUi")
        .and_then(|path_item| path_item.post.as_mut())
        .ok_or_else(|| { "OpenAPI operation POST /persistLogFromUi is missing".to_owned() })?;
    operation.summary = Some("Log general information from UX".into());

    Ok(())
}

pub fn prepareRocketRoutes(
    catalog: &PluginCatalog,
    base_url_extension: &str
) -> Result<HashMap<String, Vec<Route>>, String> {
    let settings = OpenApiSettings::new();

    let (mut endpoints, mut openapi_spec) =
        openapi_get_routes_spec![settings:
            StaticApi::getLoginUrl,
            StaticApi::getTableRowCount,
            StaticApi::getPatientList,
            StaticApi::persistLogFromUi,
            StaticApi::persistPatient
        ];

    extend_static_openapi(&mut openapi_spec)?;
    PluginRouteFactory::extend_openapi(&mut openapi_spec, catalog)?;

    let multiline_parameter_count = mark_query_parameters_as_multiline(&mut openapi_spec, "query")?;

    log::info!(target: crate::LOGGER_TARGET, "Marked {} OpenAPI query parameters as multiline", multiline_parameter_count);

    openapi_spec.info.title = "Backend API".to_owned();
    openapi_spec.info.description = Some(
        "Static and dynamically registered REST API endpoints of the backend service.".to_owned()
    );

    let plugin_routes = PluginRouteFactory::routes(catalog, base_url_extension)?;
    endpoints.extend(plugin_routes);

    let normalized_base_path = normalize_base_path(base_url_extension);

    openapi_spec.servers = vec![Server {
        url: normalized_base_path,
        description: Some("Backend Service".to_owned()),
        ..Default::default()
    }];

    endpoints.push(get_openapi_route(openapi_spec, &settings));

    Ok(HashMap::from([("/".to_owned(), endpoints)]))
}

pub fn prepareRocketConfig() -> Config {
    let figment = rocket::Config::figment();
    let rocketConfig = rocket::Config::from(figment);
    return rocketConfig;
}

pub fn startApi(
    swagger: bool,
    app_state: AppState
) -> Result<thread::JoinHandle<()>, ApiStartupError> {
    let config = prepareRocketConfig();
    let thread_name = "EZFService".to_owned();
    let main_config = app_state.config().clone();

    let plugin_path = ApplicationConfig::plugin_root_dir();
    let plugin_report = Factory::load_plugins_with_policy(
        &plugin_path,
        PluginLoadPolicy::optional_all()
    ).map_err(ApiStartupError::Plugin)?;

    let catalog = Factory::plugin_catalog();
    let missing_required = missing_required_api_endpoints(&catalog);
    if !missing_required.is_empty() {
        return Err(
            ApiStartupError::PluginReadiness(
                format!(
                    "required API endpoints are not provided by loaded plugins: {}",
                    missing_required.join(", ")
                )
            )
        );
    }

    Factory::check_readiness().map_err(ApiStartupError::PluginReadiness)?;
    let plugin_runtime_config = PluginRuntimeConfig::from_environment();

    log::info!(target: crate::LOGGER_TARGET, "{}", format!(
        "Plugin startup completed: loaded={}, skipped={}, optional failures={}, readiness=ready, call_timeout={:?}, unload_timeout={:?}, max_concurrent_calls={}",
        plugin_report.loaded_count(),
        plugin_report.skipped_already_loaded.len(),
        plugin_report.failure_count(),
        plugin_runtime_config.call_timeout,
        plugin_runtime_config.unload_timeout,
        plugin_runtime_config.max_concurrent_calls
    ));

    let base_url_extension = main_config.baseUrlExtension.clone().unwrap_or_else(|| "/".to_owned());
    let routes_map = prepareRocketRoutes(&catalog, &base_url_extension).map_err(
        ApiStartupError::RoutePreparation
    )?;

    let api_thread = thread::Builder
        ::new()
        .name(thread_name.clone())
        .spawn(move || {
            let runtime = rocket::tokio::runtime::Builder
                ::new_multi_thread()
                .worker_threads(config.workers.max(2))
                .thread_name(&thread_name)
                .enable_all()
                .build()
                .expect("Failed to create Rocket Tokio runtime");

            runtime.block_on(async move {
                match preapreRocketRestApi(swagger, config, routes_map, app_state).launch().await {
                    Ok(_) =>
                        log::info!(target: crate::LOGGER_TARGET, "Rocket API shutdown completed normally"),
                    Err(error) =>
                        log::error!(target: crate::LOGGER_TARGET, "Rocket API terminated with an error: {}", error),
                }
            });
        })
        .map_err(|error|
            ApiStartupError::RoutePreparation(format!("failed to spawn API thread: {error}"))
        )?;

    if swagger {
        log::warn!(target: crate::LOGGER_TARGET, "BACKEND IS RUNNING WITH SWAGGER UI !!!");
    } else {
        log::warn!(target: crate::LOGGER_TARGET, "BACKEND IS RUNNING WITHOUT SWAGGER UI !!!");
    }

    Ok(api_thread)
}

pub fn preapreRocketRestApi(
    swagger: bool,
    config: Config,
    routes_map: HashMap<String, Vec<Route>>,
    app_state: AppState
) -> Rocket<Build> {
    let base_url_extension = normalize_base_path(
        app_state.config().baseUrlExtension.as_deref().unwrap_or("/")
    );

    let mut api = rocket::custom(config);

    api = api.mount("/", routes![StaticApi::login]);
    api = api.mount("/", routes![StaticApi::logout]);
    api = api.mount("/", routes![StaticApi::redirect]);
    api = api.mount("/", routes![StaticApi::isAuthenticated]);
    api = api.mount("/", routes![StaticApi::healthz, StaticApi::readyz]);
    api = api.mount(
        &base_url_extension,
        routes![StaticApi::getLogout, StaticApi::getLogoutUrl, StaticApi::getVersion]
    );

    for routes in routes_map.into_values() {
        api = api.mount(&base_url_extension, routes);
    }

    api = api.mount("/", routes![StaticApi::all_options]);

    if swagger {
        let openapi_url = join_api_path(&base_url_extension, "openapi.json");
        let swagger_mount = join_api_path(&base_url_extension, "docs");
        let mut ui_config = SwaggerUIConfig {
            url: openapi_url,
            ..Default::default()
        };

        ui_config.show_extensions = true;
        ui_config.max_displayed_tags = 10;
        ui_config.default_model_expand_depth = 3;
        ui_config.doc_expansion = rocket_okapi::swagger_ui::DocExpansion::List;
        ui_config.default_model_rendering =
            rocket_okapi::swagger_ui::DefaultModelRendering::Example;

        let mut swagger_routes: Vec<Route> = make_swagger_ui(&ui_config).into();

        let route_count_before = swagger_routes.len();

        swagger_routes.retain(|route| {
            if route.method != rocket::http::Method::Get {
                return true;
            }

            let path = route.uri.to_string();
            !matches!(path.as_str(), "/index.css" | "/swagger-initializer.js")
        });

        let removed_route_count = route_count_before - swagger_routes.len();
        if removed_route_count != 2 {
            log::warn!(target: crate::LOGGER_TARGET, "Expected exactly one Swagger /index.css and /swagger-initializer.js route, removed {}", removed_route_count);
        }

        swagger_routes.extend(
            routes![StaticApi::swagger_index_css, StaticApi::swagger_initializer]
        );

        api = api.mount(swagger_mount, swagger_routes);

        //api = api.mount(swagger_mount, make_swagger_ui(&ui_config));
    }

    addFairings(api.manage(app_state))
}

struct ApiLifecycle;

#[rocket::async_trait]
impl Fairing for ApiLifecycle {
    fn info(&self) -> Info {
        Info {
            name: "EZF API lifecycle",
            kind: Kind::Liftoff | Kind::Shutdown,
        }
    }

    async fn on_liftoff(&self, _rocket: &Rocket<Orbit>) {
        log::info!(target: crate::LOGGER_TARGET, "EZF API is ready to serve requests");
    }

    async fn on_shutdown(&self, rocket: &Rocket<Orbit>) {
        if let Some(state) = rocket.state::<AppState>() {
            state.mark_shutting_down();
        }

        // `PluginHost::Factory` does not expose a bulk plugin-shutdown operation in the
        // current API. Use the existing public lifecycle primitives instead. We snapshot the
        // plugin ids first so a failed unload does not prevent the remaining plugins from being
        // attempted during process shutdown.
        let result = rocket::tokio::task::spawn_blocking(|| {
            let plugin_ids = PluginHost::Factory::loaded_plugin_ids();
            let mut failures = Vec::new();

            for id in plugin_ids {
                if let Err(error) = PluginHost::Factory::unload_plugin(id) {
                    failures.push(format!("plugin id {}: {}", id, error));
                }
            }

            if failures.is_empty() {
                Ok(())
            } else {
                Err(failures.join("; "))
            }
        }).await;

        match result {
            Ok(Ok(())) =>
                log::info!(target: crate::LOGGER_TARGET, "Plugin host shutdown completed"),
            Ok(Err(error)) =>
                log::error!(
                    target: crate::LOGGER_TARGET,
                    "Plugin host shutdown completed with errors: {}",
                    error
                ),
            Err(error) =>
                log::error!(
                    target: crate::LOGGER_TARGET,
                    "Plugin host shutdown worker failed: {}",
                    error
                ),
        }
    }
}

fn addFairings(mut api: Rocket<Build>) -> Rocket<Build> {
    api = ApiCors::addCors(api);
    api.attach(ApiLifecycle)
}
