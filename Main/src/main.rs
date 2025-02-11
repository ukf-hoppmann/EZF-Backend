#![allow(non_snake_case)]

use UserApi::ApiHelper::ApiStartUp;

fn main() {

    let apiThread = ApiStartUp::startApi();
    let _ = apiThread.unwrap().join();

}
