use rocket::{get, options, serde::json::Json};
use rocket_okapi::openapi;

use crate::ApiHelper::{ProcessTracker::ApiCalls::processGetPatientList, RequestGuards::ApiKey::ApiKey};




#[options("/<_..>")]
pub fn all_options() {}



#[openapi]
#[get("/test")]
pub fn getTest(_key: ApiKey) -> Json<bool>{
    Json(true)
}




#[openapi]
#[get("/getPatientList/<dataOption>")]
// pub fn getPatientList(_key: ApiKey, dataResource: &str) -> Json<Vec<PatientCore>>{
pub fn getPatientList(_key: ApiKey, dataOption:  &str) -> Json<bool>{

    processGetPatientList(dataOption);

    Json(true)
}

