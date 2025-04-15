#![allow(non_snake_case)]

//use rweb::{post, serve};
use UserApi::ApiHelper::ApiStartUp;

mod setup;

// #[post("/redirect")]
// fn redirect() -> String {
//     String::from("this returns 200 with text/plain mime type")
// }

#[tokio::main]
async fn main() {
    let result = setup::prepareStartup();
    if result.is_ok() {
        //serve(redirect()).run(([127, 0, 0, 1], 8080)).await;

        let apiThread = ApiStartUp::startApi();
        let _ = apiThread.unwrap().join();
    } else {
        println!("Error: {:?}", result.err());
    }
}
