use rocket::{get, options, serde::json::Json};
use rocket_okapi::openapi;

use crate::ApiHelper::RequestGuards::ApiKey::ApiKey;




#[options("/<_..>")]
pub fn all_options() {}



#[openapi]
#[get("/test")]
pub fn getTest(_key: ApiKey) -> Json<bool>{
    Json(true)
}




#[openapi]
#[get("/getPatientList")]
pub fn getPatientList(_key: ApiKey) -> Json<Vec<PatientCore>>{
    Json(true)
}

