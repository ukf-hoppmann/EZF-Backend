use rocket::{http::Header, local::blocking::{Client, LocalRequest}};

use crate::ApiHelper::ApiStartUp;


/*
    This function returns a client for the rocket server in order to test the api
*/
pub(crate) fn getClient() -> Client {
    let rocketConfig = ApiStartUp::prepareRocketConfig();
    let rocketRoutes = ApiStartUp::prepareRocketRoutes();
    let rocket = ApiStartUp::preapreRocketRestApi(rocketConfig, rocketRoutes);
    let client = Client::tracked(rocket).unwrap();
    client
}


/*
    This function prepares the header for the request
    It returns a request
    It adds standard headers to the request like the api key
*/

pub(crate) fn prepareHeader(mut request: LocalRequest) -> LocalRequest {
    request.add_header(Header::new("x-api-key", "1234"));
    request
}




pub(crate) fn getRootPath() -> String {
    let rootpath = std::env::current_dir()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf()
            .to_string_lossy()
            .to_string();

    return rootpath;
}