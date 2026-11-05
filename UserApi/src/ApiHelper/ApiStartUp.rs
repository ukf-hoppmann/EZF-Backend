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
use crate::RestApi::query::mark_query_parameters_as_multiline;
use crate::RestApi::{ StaticApi, DynamicApi::PluginRouteFactory };
use PluginContracts::ApiContract::{ PluginCatalog, PluginHttpMethod };
use PluginHost::PluginHostInstance::{ PluginHostInstance, PluginLoadPolicy, PluginManagerError };
use rocket::{ routes, Build, Config, Orbit, Rocket, Route, fairing::{ Fairing, Info, Kind } };
use rocket_okapi::okapi::openapi3::{ OpenApi, Server };
use rocket_okapi::{ get_openapi_route, openapi_get_routes_spec };
use rocket_okapi::settings::OpenApiSettings;
use rocket_okapi::swagger_ui::{ make_swagger_ui, SwaggerUIConfig };

use crate::ApiHelper::AppState::AppState;
use std::{ collections::HashMap, fmt, sync::Arc, thread, time::Duration };

pub const REQUIRED_API_ENDPOINTS: &[(PluginHttpMethod, &str)] = &[
    (PluginHttpMethod::Get, "/getTableRowCount"),
    (PluginHttpMethod::Get, "/getPatientList"),
    (PluginHttpMethod::Post, "/persistPatient"),
    (PluginHttpMethod::Get, "/getTreeByProcessId"),
    (PluginHttpMethod::Get, "/getTreeByProcessValueId"),
    (PluginHttpMethod::Get, "/getProcessListById"),
    (PluginHttpMethod::Get, "/getProcessById"),
    (PluginHttpMethod::Get, "/getFormById"),
    (PluginHttpMethod::Get, "/getRecursiveFormById"),
    (PluginHttpMethod::Get, "/getFieldExtension"),
    (PluginHttpMethod::Get, "/getViewByProcessIdRowCount"),
    (PluginHttpMethod::Get, "/getViewByProcessId"),
    (PluginHttpMethod::Get, "/exportDataset"),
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

/// Resolves the required endpoint set directly through the precomputed PluginHost route index.
/// This is used by per-request readiness checks so they do not clone the full plugin catalog.
pub fn required_api_endpoint_status(
    plugin_host: &PluginHostInstance
) -> (Vec<String>, Vec<String>) {
    let owners = plugin_host.plugin_names_for_endpoints(REQUIRED_API_ENDPOINTS);
    let mut missing = Vec::new();
    let mut names = Vec::new();

    for ((method, path), owner) in REQUIRED_API_ENDPOINTS.iter().zip(owners) {
        match owner {
            Some(name) => names.push(name),
            None => missing.push(format!("{} {}", method, path)),
        }
    }

    names.sort_by_key(|name| name.to_ascii_lowercase());
    names.dedup_by(|left, right| left.eq_ignore_ascii_case(right));
    (missing, names)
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
            StaticApi::persistLogFromUi,
        ];

    extend_static_openapi(&mut openapi_spec)?;
    PluginRouteFactory::extend_openapi(&mut openapi_spec, catalog)?;

    let multiline_parameter_count = mark_query_parameters_as_multiline(&mut openapi_spec, "query")?;

    log::info!(target: crate::LOGGER_TARGET, "Marked {} OpenAPI query parameters as multiline", multiline_parameter_count);

    openapi_spec.info.title = "Backend API".to_owned();
    openapi_spec.info.description = Some(
        "The Backend provides the central REST API and application services of the EZF platform. It coordinates core business functionality, manages domain-specific plugins and data-source integrations, and provides standardized access to patient data, process management, and other application services. Its modular architecture enables extensible functionality while maintaining a consistent API interface across the platform.".to_owned()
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
    let plugin_host = Arc::clone(app_state.plugin_host());
    log::info!(
        target: crate::LOGGER_TARGET,
        "Plugin API dispatch admission configured: capacity={} (EZF_API_PLUGIN_DISPATCH_CAPACITY)",
        app_state.plugin_dispatch_capacity()
    );

    let plugin_path = plugin_host.config().plugin_root.to_string_lossy().into_owned();
    let plugin_runtime_config = plugin_host.config().runtime;
    let plugin_report = plugin_host
        .load_plugins_with_policy_and_config(
            &plugin_path,
            PluginLoadPolicy::optional_all(),
            plugin_runtime_config
        )
        .map_err(ApiStartupError::Plugin)?;

    // Load the database capability before mounting routes, but do not probe SQL Server here.
    // In Docker/container environments the SQL Server container can become ready after this
    // process starts. A missing/broken DataSource plugin is still a startup/configuration error;
    // a temporary TCP/database outage is handled by `/readyz` and can recover on later probes.
    let (database_plugins_loaded, database_load_error) = match
        plugin_host.load_database_plugins_with_config(plugin_runtime_config)
    {
        Ok(loaded) => (loaded, None),
        Err(error) => {
            log::error!(target: crate::LOGGER_TARGET, "Database plugin startup load failed: {}", error);
            (0, Some(error))
        }
    };

    // Ensure exactly one DataSource plugin is registered. This is a static composition error,
    // unlike a temporary SQL Server outage, and cannot recover merely by waiting for /readyz.
    if let Err(error) = plugin_host.with_database_plugin(|_| ()) {
        let detail = database_load_error
            .as_deref()
            .map(|load_error| format!("; plugin loader error: {load_error}"))
            .unwrap_or_default();
        return Err(
            ApiStartupError::PluginReadiness(
                format!("database plugin initialization failed: {error}{detail}")
            )
        );
    }

    // Startup gates on API/plugin composition only. Database connectivity is intentionally
    // deferred to `/readyz`, which keeps returning 503 until the database is actually reachable.
    let (readiness_status, readiness_json) = StaticApi::build_startup_readiness_report(
        plugin_host.as_ref()
    );
    if readiness_status != rocket::http::Status::Ok {
        let readiness = readiness_json.into_inner();
        return Err(
            ApiStartupError::PluginReadiness(
                format!(
                    "startup API readiness failed: status={}, missing_required_api_endpoints=[{}], unhealthy_required_api_plugins=[{}]",
                    readiness.status,
                    readiness.missing_required_api_endpoints.join(", "),
                    readiness.unhealthy_required_api_plugins.join(", ")
                )
            )
        );
    }

    if let Some(error) = database_load_error {
        log::warn!(target: crate::LOGGER_TARGET, "Database plugin loader reported a non-fatal error while a DataSource plugin remains available: {}", error);
    }

    let catalog = plugin_host.plugin_catalog();
    log::info!(target: crate::LOGGER_TARGET, "{}", format!(
        "Plugin startup completed: api_loaded={}, database_loaded={}, skipped={}, optional_failures={}, api_readiness=ready, database_probe=deferred_to_readyz, call_timeout={:?}, unload_timeout={:?}, worker_threads={}, max_concurrent_calls={}, queue_capacity={}",
        plugin_report.loaded_count(),
        database_plugins_loaded,
        plugin_report.skipped_already_loaded.len(),
        plugin_report.failure_count(),
        plugin_runtime_config.call_timeout,
        plugin_runtime_config.unload_timeout,
        plugin_runtime_config.worker_threads,
        plugin_runtime_config.max_concurrent_calls,
        plugin_runtime_config.queue_capacity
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

    #[cfg(not(all(feature = "component-test-auth", debug_assertions)))]
    {
        api = api.mount("/", routes![StaticApi::login]);
    }
    #[cfg(all(feature = "component-test-auth", debug_assertions))]
    {
        // In this test build, the ordinary GET /login route creates the component-test session.
        // The frontend keeps using the same entry point; there is no separate POST/bootstrap URL.
        api = api.mount("/", routes![StaticApi::component_test_login]);
    }
    api = api.mount("/", routes![StaticApi::logout]);
    api = api.mount("/", routes![StaticApi::redirect]);
    api = api.mount("/", routes![StaticApi::isAuthenticated]);
    api = api.mount("/", routes![StaticApi::healthz, StaticApi::readyz]);
    api = api.mount(
        &base_url_extension,
        routes![
            StaticApi::getLogout,
            StaticApi::getLogoutUrl,
            StaticApi::getVersion,
            StaticApi::getPluginCatalog
        ]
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
        log::info!(target: crate::LOGGER_TARGET, "EZF API process started; full application readiness is reported by /readyz");

        // Sample dispatch and plugin-worker occupancy once per second only during an explicit
        // performance run. Snapshot records share the same application log as per-request timing
        // records so the load-test runner can extract one bounded time window.
        if crate::ApiHelper::PerformanceTiming::enabled() {
            let Some(state) = _rocket.state::<AppState>().cloned() else {
                log::warn!(
                    target: crate::LOGGER_TARGET,
                    "API performance snapshots are enabled, but AppState is unavailable"
                );
                return;
            };
            rocket::tokio::spawn(async move {
                let mut ticker = rocket::tokio::time::interval(Duration::from_secs(1));
                ticker.set_missed_tick_behavior(rocket::tokio::time::MissedTickBehavior::Skip);
                loop {
                    ticker.tick().await;
                    if state.is_shutting_down() {
                        break;
                    }
                    state.log_plugin_dispatch_snapshot();
                    for plugin in state.plugin_host().plugin_health() {
                        log::info!(
                            target: crate::LOGGER_TARGET,
                            "PLUGIN_HOST_SNAPSHOT component={} state={:?} executor={} worker_pid={} active_calls={} queued_jobs={} running_workers={} worker_threads={} max_concurrent_calls={} max_parallel_plugin_calls={} queue_capacity={} total_calls={} completed_calls={} failed_calls={} rejected_calls={} timed_out_calls={} timed_out_active_calls={}",
                            plugin.name,
                            plugin.state,
                            plugin.executor.as_str(),
                            plugin.worker_pid.map(|pid| pid.to_string()).unwrap_or_else(|| "none".to_owned()),
                            plugin.active_calls,
                            plugin.queued_jobs,
                            plugin.running_workers,
                            plugin.worker_threads,
                            plugin.max_concurrent_calls,
                            plugin.max_parallel_plugin_calls,
                            plugin.queue_capacity,
                            plugin.total_calls,
                            plugin.completed_calls,
                            plugin.failed_calls,
                            plugin.rejected_calls,
                            plugin.timed_out_calls,
                            plugin.timed_out_active_calls,
                        );
                    }
                }
            });
        }
    }

    async fn on_shutdown(&self, rocket: &Rocket<Orbit>) {
        let Some(state) = rocket.state::<AppState>() else {
            log::warn!(target: crate::LOGGER_TARGET, "AppState unavailable during API shutdown; explicit plugin host cannot be unloaded");
            return;
        };
        state.mark_shutting_down();
        let plugin_host = Arc::clone(state.plugin_host());

        // Record the process workers before unload removes their health entries. This makes a
        // graceful SIGTERM-driven shutdown observable without enabling API performance timing.
        let health = plugin_host.plugin_health();
        let process_workers = health
            .iter()
            .filter(|plugin| plugin.worker_pid.is_some())
            .count();
        log::info!(
            target: crate::LOGGER_TARGET,
            "PLUGIN_SHUTDOWN_BEGIN registered_plugins={} process_workers={}",
            health.len(),
            process_workers,
        );
        for plugin in &health {
            if let Some(worker_pid) = plugin.worker_pid {
                log::info!(
                    target: crate::LOGGER_TARGET,
                    "PLUGIN_WORKER_SHUTDOWN_BEGIN component={} executor={} worker_pid={} state={:?}",
                    plugin.name,
                    plugin.executor.as_str(),
                    worker_pid,
                    plugin.state,
                );
            }
        }

        // Snapshot plugin ids first so one failed unload does not prevent the remaining plugins
        // from being attempted during process shutdown.
        let result = rocket::tokio::task::spawn_blocking(move || {
            let plugin_ids = plugin_host.loaded_plugin_ids();
            let mut failures = Vec::new();

            for id in plugin_ids {
                log::info!(target: crate::LOGGER_TARGET, "PLUGIN_UNLOAD_BEGIN plugin_id={}", id);
                match plugin_host.unload_plugin(id) {
                    Ok(()) =>
                        log::info!(
                        target: crate::LOGGER_TARGET,
                        "PLUGIN_UNLOAD_COMPLETE plugin_id={}",
                        id,
                    ),
                    Err(error) => {
                        log::error!(
                            target: crate::LOGGER_TARGET,
                            "PLUGIN_UNLOAD_FAILURE plugin_id={} error={}",
                            id,
                            error,
                        );
                        failures.push(format!("plugin id {}: {}", id, error));
                    }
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
