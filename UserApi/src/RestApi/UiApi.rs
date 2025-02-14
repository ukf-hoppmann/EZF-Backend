use rocket::{get, options, serde::json::Json};
use rocket_okapi::openapi;
use Entities::Data::PatientCore::PatientCore;

use crate::ApiHelper::ProcessTracker::ApiCalls::processGetPatientList;




#[options("/<_..>")]
pub fn all_options() {}



#[openapi]
#[get("/test")]
// pub fn getTest(_key: ApiKey) -> Json<bool>{
pub fn getTest() -> Json<bool>{
    Json(true)
}



/*
    This Api endpoint is used to get the patient list
*/
#[openapi]
#[get("/getPatientList")]
// pub fn getPatientList(_key: ApiKey, dataOption:  &str) -> Json<Vec<PatientCore>>{
    pub fn getPatientList() -> Json<Vec<PatientCore>>{

    let result = processGetPatientList();
    let returnData = match result {
        Ok(data) => Json(data),
        Err(_) => Json(Vec::new()),
    };
    println!("ReturnData: {:?}", returnData);
    return returnData;
}





// /*
//     This Api endpoint is used to get the patient list
// */
// #[openapi]
// #[get("/getPatientList/<dataOption>")]
// // pub fn getPatientList(_key: ApiKey, dataOption:  &str) -> Json<Vec<PatientCore>>{
//     pub fn getPatientList(dataOption:  &str) -> Json<Vec<PatientCore>>{


//     let result = processGetPatientList(dataOption);
//     let returnData = match result {
//         Ok(data) => Json(data),
//         Err(_) => Json(Vec::new()),
//     };

//     return returnData;
// }

