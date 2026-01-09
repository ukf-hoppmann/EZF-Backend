//! This module provides helper functions for starting and configuring the Rocket-based REST API.
//!
//! # Features
//! - Conditional compilation for `ux_testing`, `no_ux_testing`, `swagger`, and `noswagger` features.
//! - Route preparation based on feature flags, including test and regular API endpoints.
//! - Rocket configuration setup using figment.
//! - API startup in a separate thread with logging for Swagger UI status.
//! - Mounting of API routes and Swagger UI (if enabled).
//! - Addition of CORS fairings to the Rocket instance.
//!
//! # Main Functions
//! - `prepareRocketRoutes`: Prepares a map of API routes depending on the enabled features.
//! - `prepareRocketConfig`: Loads and returns the Rocket configuration.
//! - `startApi`: Starts the API server in a new thread and logs the Swagger UI status.
//! - `preapreRocketRestApi`: Mounts routes, Swagger UI, and fairings to the Rocket instance.
//! - `addFairings`: Adds CORS headers to the Rocket server.
//!
//! # Usage
//! Use `startApi()` to launch the REST API server. The configuration and routes are prepared automatically based on the enabled features.
use super::ApiFairings::ApiCors;
use crate::RestApi::ApiDef;
use rocket::{routes, Build, Config, Rocket, Route};
use rocket_okapi::openapi_get_routes;
#[cfg(feature = "swagger")]
use rocket_okapi::swagger_ui::{make_swagger_ui, SwaggerUIConfig};
use std::{collections::HashMap, thread};
use Infrastructure::MainSetup::MainConfigFactory;

#[cfg(feature = "no_ux_testing")]
pub fn prepareRocketRoutes() -> HashMap<String, Vec<Route>> {
    let routesVec = openapi_get_routes![
        // regulary API functions
        ApiDef::getLoginUrl,
        ApiDef::getLogoutUrl,
        ApiDef::getLogout,
        // new API function calls
        ApiDef::getTableRowCount,
        ApiDef::getPatientList,
        ApiDef::getProcessListById,
        ApiDef::getProcessById,
        ApiDef::getFormById,
        ApiDef::getViewByProcessIdRowCount,
        ApiDef::getViewByProcessId,
        // new API function calls as test version for swagger ui
        ApiDef::getTableRowCountTest,
        ApiDef::getPatientListTest,
        ApiDef::getProcessListByIdTest,
        ApiDef::getProcessByIdTest,
        ApiDef::getFormByIdTest,
        ApiDef::getViewByProcessIdRowCountTest,
        ApiDef::getViewByProcessIdTest,
        // persiting API functon calls
        ApiDef::persistLogFromUi,
        ApiDef::persistProcessTemplate,
        ApiDef::persistProcessForm,
        ApiDef::persistPatient,
    ];

    let mut openApiRouteMap = HashMap::new();
    openApiRouteMap.insert("/".to_string(), routesVec);
    return openApiRouteMap;
}

#[cfg(feature = "ux_testing")]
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
        ApiDef::getViewByProcessIdRowCount,
        ApiDef::getViewByProcessId,
        // new API function calls as test version for swagger ui
        ApiDef::getTableRowCountTest,
        ApiDef::getPatientListTest,
        ApiDef::getProcessListByIdTest,
        ApiDef::getProcessByIdTest,
        ApiDef::getFormByIdTest,
        ApiDef::getViewByProcessIdRowCountTest,
        ApiDef::getViewByProcessIdTest,
        // new API function calls as test version for swagger ui
        // persiting API functon calls
        ApiDef::persistLogFromUi,
        ApiDef::persistProcessTemplate,
        ApiDef::persistProcessForm,
        ApiDef::persistPatient,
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
    let threadName = Common::Helper::Functions::to_static_str("UserApi".to_string());

    let apiThread = Some(thread::spawn(move || {
        rocket::tokio::runtime::Builder::new_current_thread()
            .worker_threads(rocketConfig.workers)
            .thread_name(threadName)
            .enable_all()
            .build()
            .expect(&format!("Creation of thread {} failed", threadName))
            .block_on(async move {
                let _ = preapreRocketRestApi(rocketConfig, routesMap).launch().await;
            });
    }));

    #[cfg(feature = "no_ux_testing")]
    {
        Common::Logging::Logger::Log::Dump(
            "BACKEND IS RUNNING WITH SECURE LOGIN FOR NORMAL USE !!!",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Warn,
            &[],
        );
    }
    #[cfg(feature = "ux_testing")]
    {
        Common::Logging::Logger::Log::Dump(
            "BACKEND IS RUNNING WITHOUT SECURE LOGIN FOR UX TESTING PURPOSES !!!",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Warn,
            &[],
        );
    }

    #[cfg(feature = "noswagger")]
    {
        Common::Logging::Logger::Log::Dump(
            "BACKEND IS RUNNING WITHOUT SWAGGER UI !!!",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Warn,
            &[],
        );
    }
    #[cfg(feature = "swagger")]
    {
        Common::Logging::Logger::Log::Dump(
            "BACKEND IS RUNNING WITH SWAGGER UI !!!",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Warn,
            &[],
        );
    }

    return apiThread;
}

#[cfg(feature = "no_ux_testing")]
pub fn preapreRocketRestApi(
    config: Config,
    routesMap: HashMap<String, Vec<Route>>,
) -> Rocket<Build> {
    let mainConfig = MainConfigFactory::getConfig();
    let baseUrlExtension = match mainConfig.baseUrlExtension {
        Some(baseUrlExtension) => baseUrlExtension,
        None => "/".to_string(),
    };

    let mut api = rocket::custom(config);
    api = api.mount("/", routes![ApiDef::getRedirect]);
    api = api.mount("/", routes![ApiDef::getAuthorize]);
    api = api.mount(&baseUrlExtension, routes![ApiDef::getVersion]);

    // add routes to the rocket server
    for routeUri in routesMap.keys() {
        if let Some(routes) = routesMap.get(routeUri) {
            api = api.mount(&baseUrlExtension, routes.clone());
            api = api.mount("/", routes![ApiDef::all_options]);
        }

        #[cfg(feature = "swagger")]
        {
            // deep_linking: false,
            // display_operation_id: false,
            // default_model_expand_depth: 1,
            // default_model_rendering: DefaultModelRendering::Example,
            // default_models_expand_depth: 1,
            // display_request_duration: false,
            // doc_expansion: DocExpansion::List,
            // filter: Filter::Bool(false),
            // max_displayed_tags: 0,
            // show_extensions: false,
            // show_common_extensions: false,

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

            // Add swagger ui
            let swaggerUri = format!("{}{}/docs", routeUri, baseUrlExtension);
            api = api.mount(swaggerUri, make_swagger_ui(&uiConfig));
        }
    }

    api = addFairings(api);

    return api;
}

#[cfg(feature = "ux_testing")]
pub fn preapreRocketRestApi(
    config: Config,
    routesMap: HashMap<String, Vec<Route>>,
) -> Rocket<Build> {
    let mainConfig = MainConfigFactory::getConfig();
    let baseUrlExtension = match mainConfig.baseUrlExtension {
        Some(baseUrlExtension) => baseUrlExtension,
        None => "/".to_string(),
    };

    let mut api = rocket::custom(config);
    api = api.mount(&baseUrlExtension, routes![ApiDef::getVersion]);

    // add routes to the rocket server
    for routeUri in routesMap.keys() {
        if let Some(routes) = routesMap.get(routeUri) {
            api = api.mount(&baseUrlExtension, routes.clone());
            api = api.mount("/", routes![ApiDef::all_options]);
        }

        #[cfg(feature = "swagger")]
        {
            // deep_linking: false,
            // display_operation_id: false,
            // default_model_expand_depth: 1,
            // default_model_rendering: DefaultModelRendering::Example,
            // default_models_expand_depth: 1,
            // display_request_duration: false,
            // doc_expansion: DocExpansion::List,
            // filter: Filter::Bool(false),
            // max_displayed_tags: 0,
            // show_extensions: false,
            // show_common_extensions: false,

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

            // Add swagger ui
            let swaggerUri = format!("{}{}/docs", routeUri, baseUrlExtension);
            api = api.mount(swaggerUri, make_swagger_ui(&uiConfig));
        }
    }

    api = addFairings(api);

    return api;
}

fn addFairings(mut api: Rocket<Build>) -> Rocket<Build> {
    // add cors headers to the response
    api = ApiCors::addCors(api);

    return api;
}
