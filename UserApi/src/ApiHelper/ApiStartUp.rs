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
use Infrastructure::MainSetup::MainConfigFactory;
use rocket::{ Build, Config, Rocket, Route, routes };
use rocket_okapi::openapi_get_routes;
#[cfg(feature = "swagger")]
use rocket_okapi::swagger_ui::{ SwaggerUIConfig, make_swagger_ui };
use std::{ collections::HashMap, thread };

pub fn prepareRocketRoutes() -> HashMap<String, Vec<Route>> {
    let routesVec = openapi_get_routes![
        // regulary API functions
        ApiDef::getLoginUrl,
        // new API function calls
        ApiDef::getTableRowCount,
        ApiDef::getPatientList,
        ApiDef::getProcessListById,
        ApiDef::getProcessById,
        ApiDef::getFormById,
        ApiDef::getRecursiveFormById,
        ApiDef::getFieldExtension,
        ApiDef::getViewByProcessIdRowCount,
        ApiDef::getViewByProcessId,
        // new API function calls as test version for swagger ui
        ApiDef::getTableRowCountTest,
        ApiDef::getPatientListTest,
        ApiDef::getProcessListByIdTest,
        ApiDef::getProcessByIdTest,
        ApiDef::getFormByIdTest,
        ApiDef::getRecursiveFormByIdTest,
        ApiDef::getFieldExtensionTest,
        ApiDef::getViewByProcessIdRowCountTest,
        ApiDef::getViewByProcessIdTest,
        // persiting API functon calls
        ApiDef::persistLogFromUi,
        ApiDef::persistProcessTemplate,
        ApiDef::persistProcessForm,
        ApiDef::persistRecursiveProcessForm,
        ApiDef::persistPatient,
        // Variant filter API functon calls
        ApiDef::loadSnvData,
        ApiDef::getSnvCache
    ];

    let mut openApiRouteMap = HashMap::new();
    openApiRouteMap.insert("/".to_string(), routesVec);
    return openApiRouteMap;
}

pub fn prepareRocketConfig() -> Config {
    let figment = rocket::Config::figment();
    let rocketConfig = rocket::Config::from(figment);
    return rocketConfig;
}

pub fn startApi() -> Option<thread::JoinHandle<()>> {
    let rocketConfig = prepareRocketConfig();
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
                .worker_threads(rocketConfig.workers)
                .thread_name(&threadName)
                .enable_all()
                .build()
                .expect(&format!("Creation of thread {} failed", &threadName));

            runtime.block_on(async move {
                let _ = preapreRocketRestApi(rocketConfig, routesMap)
                    .manage(oidc_config)
                    .launch().await;
            });
        })
    );

    #[cfg(feature = "login_required")]
    {
        Common::Logging::Logger::Log::Dump(
            "BACKEND IS RUNNING WITH SECURE LOGIN FOR TEST AND PRODUCTIVE USE !!!",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Warn,
            &[]
        );
    }
    #[cfg(feature = "no_login_required")]
    {
        Common::Logging::Logger::Log::Dump(
            "BACKEND IS RUNNING WITHOUT SECURE LOGIN FOR DEVELOPMENT PURPOSES !!!",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Warn,
            &[]
        );
    }

    #[cfg(feature = "noswagger")]
    {
        Common::Logging::Logger::Log::Dump(
            "BACKEND IS RUNNING WITHOUT SWAGGER UI !!!",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Warn,
            &[]
        );
    }
    #[cfg(feature = "swagger")]
    {
        Common::Logging::Logger::Log::Dump(
            "BACKEND IS RUNNING WITH SWAGGER UI !!!",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Warn,
            &[]
        );
    }

    return apiThread;
}

pub fn preapreRocketRestApi(
    config: Config,
    routesMap: HashMap<String, Vec<Route>>
) -> Rocket<Build> {
    let mainConfig = MainConfigFactory::get_config();
    let baseUrlExtension = match mainConfig.baseUrlExtension {
        Some(baseUrlExtension) => baseUrlExtension,
        None => "/".to_string(),
    };

    let mut api = rocket::custom(config);
    #[cfg(feature = "login_required")]
    {
        api = api.mount("/", routes![ApiDef::login]);
        api = api.mount("/", routes![ApiDef::logout]);
        api = api.mount("/", routes![ApiDef::redirect]);
        api = api.mount("/", routes![ApiDef::isAuthenticated]);
        api = api.mount(format!("{}/", &baseUrlExtension), routes![ApiDef::getLogout]);
        api = api.mount(format!("{}/", &baseUrlExtension), routes![ApiDef::getLogoutUrl]);
    }
    api = api.mount(&baseUrlExtension, routes![ApiDef::getVersion]);

    // add routes to the rocket server
    for routeUri in routesMap.keys() {
        if let Some(routes) = routesMap.get(routeUri) {
            api = api.mount(&baseUrlExtension, routes.clone());
            api = api.mount("/", routes![ApiDef::all_options]);
        }

        #[cfg(feature = "swagger")]
        {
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
