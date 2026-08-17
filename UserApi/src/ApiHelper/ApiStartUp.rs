/// Initializes and starts the Rocket web server with configured routes and middleware.
///
/// This module handles the setup and configuration of the Rocket web framework for the User API.
/// It supports multiple feature flags for conditional compilation:
/// - `login_required`: Enables OIDC authentication with Keycloak
/// - `no_login_required`: Disables authentication for development
/// - `swagger`: Enables Swagger UI documentation
/// - `noswagger`: Disables Swagger UI
///
/// # Functions
///
/// ## prepareRocketRoutes()
/// Prepares a HashMap of API routes based on the active feature flags.
/// Routes differ between `login_required` and `no_login_required` configurations.
/// Returns a HashMap with "/" as the key and a vector of Route objects.
///
/// ## prepareRocketConfig()
/// Reads and prepares the Rocket server configuration from the application's figment configuration.
/// Returns a Config object with default settings.
///
/// ## startApi() -> Option<thread::JoinHandle<()>>
/// Spawns a new OS thread that runs the Rocket web server asynchronously.
/// Initializes OIDC configuration from MainConfigFactory and creates a Tokio runtime.
/// Logs the active configuration features (login mode and Swagger status).
/// Returns Some(thread handle) for the spawned API thread.
///
/// ## preapreRocketRestApi(config: Config, routesMap: HashMap<String, Vec<Route>>) -> Rocket<Build>
/// Constructs and configures the Rocket application instance.
/// Mounts routes based on baseUrlExtension configuration and handles conditional login routes.
/// Configures Swagger UI when enabled with custom display options.
/// Applies CORS and other fairings before returning the configured Rocket instance.
///
/// ## addFairings(mut api: Rocket<Build>) -> Rocket<Build>
/// Applies middleware fairings to the Rocket instance, including CORS policy customization.
use super::ApiFairings::ApiCors;
use crate::RestApi::ApiDef::{ self, OidcConfig };
use crate::RestApi::PluginApiContract::PluginRouteFactory;
use UseCases::Plugin::ApiContract::PluginCatalog;
use UseCases::Plugin::Factory;
use rocket::{ routes, Build, Config, Rocket, Route };
use rocket_okapi::okapi::openapi3::OpenApi;
use rocket_okapi::swagger_ui::{ make_swagger_ui, SwaggerUIConfig };
use std::{ collections::HashMap, thread };
use Infrastructure::MainSetup::MainConfigFactory;

pub fn prepareRocketRoutes() -> HashMap<String, Vec<Route>> {
    let mut endpoints = Vec::default();
    let mut openApiRouteMap = HashMap::new();
    let plugin_path = Common::Helper::Functions::getPluginRootDir();

    let standard_routes = rocket_okapi::openapi_get_routes![
        // standard API function calls
        ApiDef::getLoginUrl,
        ApiDef::getTableRowCountTest,
        ApiDef::getPatientListTest,
        ApiDef::getTableRowCount,
        ApiDef::getPatientList,
        ApiDef::persistLogFromUi,
        ApiDef::persistPatient
    ];
    endpoints.extend(standard_routes);

    let count = Factory::load_plugins(&plugin_path)
        .map_err(|error| {
            Common::Logging::Logger::Log::Dump(
                "Failed to load plugins from '{}': {}",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Error,
                &[&plugin_path, &error.to_string()]
            );
        })
        .unwrap_or(0);

    if count > 0 {
        let mut spec = OpenApi::default();
        let plugins = Factory::plugin_catalog().plugins;
        for (_, manifest) in plugins {
            let catalog = PluginCatalog::from_manifests([manifest]).unwrap();
            if PluginRouteFactory::extend_openapi(&mut spec, &catalog).is_ok() {
                let domain_routes = PluginRouteFactory::routes(&catalog, "/").unwrap();
                if !domain_routes.is_empty() {
                    endpoints.extend(domain_routes);
                }
            }
        }
    }

    openApiRouteMap.insert("/".to_string(), endpoints);
    openApiRouteMap
}

pub fn prepareRocketConfig() -> Config {
    let figment = rocket::Config::figment();
    let rocketConfig = rocket::Config::from(figment);
    return rocketConfig;
}

pub fn startApi(swagger: bool) -> Option<thread::JoinHandle<()>> {
    let config = prepareRocketConfig();
    let routesMap = prepareRocketRoutes();
    let threadName = "UserApi".to_string();

    let apiThread = Some(
        thread::spawn(move || {
            let main_config = MainConfigFactory::get_config();
            let oidc_config = OidcConfig {
                keycloak_base: main_config.oikeycloakbase,
                realm: main_config.oirealm,
                client_id: main_config.oiclientid,
                redirect_uri: main_config.oiredirectendpoint,
            };

            let runtime = rocket::tokio::runtime::Builder
                ::new_current_thread()
                .worker_threads(config.workers)
                .thread_name(&threadName)
                .enable_all()
                .build()
                .expect(&format!("Creation of thread {} failed", &threadName));

            runtime.block_on(async move {
                let _ = preapreRocketRestApi(swagger, config, routesMap)
                    .manage(oidc_config)
                    .launch().await;
            });
        })
    );

    if swagger {
        Common::Logging::Logger::Log::Dump(
            "BACKEND IS RUNNING WITH SWAGGER UI !!!",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Warn,
            &[]
        );
    } else {
        Common::Logging::Logger::Log::Dump(
            "BACKEND IS RUNNING WITHOUT SWAGGER UI !!!",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Warn,
            &[]
        );
    }

    return apiThread;
}

pub fn preapreRocketRestApi(
    swagger: bool,
    config: Config,
    routesMap: HashMap<String, Vec<Route>>
) -> Rocket<Build> {
    let mainConfig = MainConfigFactory::get_config();
    let baseUrlExtension = match mainConfig.baseUrlExtension {
        Some(baseUrlExtension) => baseUrlExtension,
        None => "/".to_string(),
    };

    let mut api = rocket::custom(config);
    api = api.mount("/", routes![ApiDef::login]);
    api = api.mount("/", routes![ApiDef::logout]);
    api = api.mount("/", routes![ApiDef::redirect]);
    api = api.mount("/", routes![ApiDef::isAuthenticated]);
    api = api.mount(format!("{}/", &baseUrlExtension), routes![ApiDef::getLogout]);
    api = api.mount(format!("{}/", &baseUrlExtension), routes![ApiDef::getLogoutUrl]);
    api = api.mount(&baseUrlExtension, routes![ApiDef::getVersion]);

    // add routes to the rocket server
    for routeUri in routesMap.keys() {
        if let Some(routes) = routesMap.get(routeUri) {
            api = api.mount(&baseUrlExtension, routes.clone());
            api = api.mount("/", routes![ApiDef::all_options]);
        }

        if swagger {
            let mut uiConfig = SwaggerUIConfig {
                url: "../openapi.json".to_owned(),
                ..Default::default()
            };

            uiConfig.show_extensions = true;
            uiConfig.max_displayed_tags = 10;
            uiConfig.default_model_expand_depth = 3;
            uiConfig.doc_expansion = rocket_okapi::swagger_ui::DocExpansion::List;
            uiConfig.default_model_rendering =
                rocket_okapi::swagger_ui::DefaultModelRendering::Example;

            let swaggerUri = format!("{}{}/docs", routeUri, baseUrlExtension);
            api = api.mount(swaggerUri, make_swagger_ui(&uiConfig));
        }
    }

    api = addFairings(api);

    return api;
}

fn addFairings(mut api: Rocket<Build>) -> Rocket<Build> {
    api = ApiCors::addCors(api);
    return api;
}
