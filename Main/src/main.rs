#![allow(non_snake_case)]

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
