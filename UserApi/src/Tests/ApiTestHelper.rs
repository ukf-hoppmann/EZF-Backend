use rocket::local::blocking::Client;

use crate::ApiHelper::ApiStartUp;



pub fn getClient() -> Client {
    let rocketConfig = ApiStartUp::prepareRocketConfig();
    let rocketRoutes = ApiStartUp::prepareRocketRoutes();
    let rocket = ApiStartUp::preapreRocketRestApi(rocketConfig, rocketRoutes);
    let client = Client::tracked(rocket).unwrap();
    client
}