#![allow(non_snake_case)]

//use rweb::{post, serve};
use UserApi::ApiHelper::ApiStartUp;

mod setup;

#[tokio::main]
async fn main() {
    let result = setup::prepareStartup();
    if result.is_ok() {
        let apiThread = ApiStartUp::startApi();
        let _ = apiThread.unwrap().join();
    } else {
        println!("Error: {:?}", result.err());
    }
}
