#![allow(non_snake_case)]

/// Prepares the startup process for the application by initializing necessary infrastructure components.
///
/// This function is typically called at the beginning of the application's lifecycle to set up
/// configurations, services, and other dependencies required for the application to run.
///
/// # Examples
///
/// ```rust
/// Infrastructure::MainSetup::prepareStartup();
/// ```
///
/// # Errors
///
/// This function may return an error if any of the required components fail to initialize.
///
/// # Panics
///
/// The function may panic if called in an invalid state or if critical resources are unavailable.
use Infrastructure::MainSetup::prepareStartup;
use UserApi::ApiHelper::ApiStartUp;

#[tokio::main]
async fn main() {
    let result = prepareStartup();
    if result.is_ok() {
        let apiThread = ApiStartUp::startApi();
        let _ = apiThread.unwrap().join();
    } else {
        println!("Error: {:?}", result.err());
    }
}
