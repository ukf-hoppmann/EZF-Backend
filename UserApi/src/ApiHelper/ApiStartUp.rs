/// Imports the `ApiCors` module from the `ApiFairings` submodule located in the parent module.
///
/// `ApiCors` is typically used to configure Cross-Origin Resource Sharing (CORS) settings
/// for the API, allowing or restricting requests from different origins as needed.
///
/// # Usage
/// This import enables the use of CORS fairings in the API startup configuration,
/// ensuring that the API can handle cross-origin requests according to the specified policies.
use super::ApiFairings::ApiCors;
use crate::RestApi::UiApi;
use rocket::{routes, Build, Config, Rocket, Route};
use rocket_okapi::openapi_get_routes;
#[cfg(feature = "swagger")]
use rocket_okapi::swagger_ui::{make_swagger_ui, SwaggerUIConfig};
use std::{collections::HashMap, thread};
use Infrastructure::MainSetup::MainConfigFactory;

/*
    This function prepares the routes for the rocket server
    It returns a hashmap of routes

    - all created routs need to be passed in here
*/
pub fn prepareRocketRoutes() -> HashMap<String, Vec<Route>> {
    let routesVec = openapi_get_routes![
        UiApi::logMessageFromUi,
        UiApi::loadProcessTemplates,
        UiApi::getLoginUrl,
        UiApi::getLogoutUrl,
        UiApi::getLogout,
        UiApi::getPatientList,
        // ProcessManger api endpoints
        UiApi::getTemplateProcessList,
        UiApi::getTemplateProcess,
        UiApi::getTemplateForm,
        UiApi::getProcessById,
        UiApi::getFormById,
        UiApi::getProcessListByPatientId,
        UiApi::getProcessByProcessValueId,
        UiApi::getFormByProcessValueId,
        UiApi::persistProcessForm,
        UiApi::persistPatient,
    ];

    let mut openApiRouteMap = HashMap::new();
    openApiRouteMap.insert("/".to_string(), routesVec);
    return openApiRouteMap;
}

/*
    This function prepares the rocket configuration
    It returns a rocket configuration
*/
pub fn prepareRocketConfig() -> Config {
    let figment = rocket::Config::figment();
    let rocketConfig = rocket::Config::from(figment);
    return rocketConfig;
}

/*
    This function starts the rocket server
    It returns a thread handle
*/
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

/*
    This function prepares the rocket server
    It returns a rocket server
*/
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
    api = api.mount("/", routes![UiApi::getRedirect]);
    api = api.mount("/", routes![UiApi::getAuthorize]);
    api = api.mount(&baseUrlExtension, routes![UiApi::getVersion]);

    // add routes to the rocket server
    for routeUri in routesMap.keys() {
        if let Some(routes) = routesMap.get(routeUri) {
            api = api.mount(&baseUrlExtension, routes.clone());
            api = api.mount("/", routes![UiApi::all_options]);
        }

        #[cfg(feature = "swagger")]
        {
            // Add swagger ui
            let swaggerUri = format!("{}{}/docs", routeUri, baseUrlExtension);
            api = api.mount(
                swaggerUri,
                make_swagger_ui(
                    &(SwaggerUIConfig {
                        url: "../openapi.json".to_owned(),
                        ..Default::default()
                    }),
                ),
            );
        }
    }

    api = addFairings(api);

    return api;
}

/*
    This function adds fairings to the rocket server
    It returns a rocket server
*/
fn addFairings(mut api: Rocket<Build>) -> Rocket<Build> {
    // add cors headers to the response
    api = ApiCors::addCors(api);

    return api;
}
