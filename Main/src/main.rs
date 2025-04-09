#![allow(non_snake_case)]

use UserApi::ApiHelper::ApiStartUp;

mod setup;

fn main() {
    setup::prepareStartup();
    let apiThread = ApiStartUp::startApi();
    let _ = apiThread.unwrap().join();
}
