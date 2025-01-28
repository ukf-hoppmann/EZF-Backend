use rocket::{get, options, serde::json::Json};
use rocket_okapi::openapi;




#[options("/<_..>")]
pub fn all_options() {}



#[openapi]
#[get("/test")]
pub fn getTest() -> Json<bool>{
    Json(true)
}


