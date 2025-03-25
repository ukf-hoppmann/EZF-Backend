use std::result;

use rocket::{get, options, serde::json::Json};
use rocket_okapi::openapi;
use Entities::Data::PatientCore::PatientCore;

use crate::ApiHelper::ProcessTracker::{ApiCalls::{processGetFormByFormId, processGetPatientList, processGetProcessByProcessId, processGetProcessListByPiz, processGetProcessTemplateList}, TempHelper::{Form, Patient, Process}};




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




/*
    This Api endpoint is used to get the process list basded on the piz of the corresponging patient
*/
#[openapi]
#[get("/getProcessListByPiz/<piz>")]
pub fn getProcessListByPiz(piz: &str) -> Json<Patient> {
    let result = processGetProcessListByPiz(piz);
    let rerturnData = match result {
        Ok(data) => Json(data),
        Err(_) => Json(Patient::new()),
    };

    println!("ReturnData: {:?}", rerturnData);

    return rerturnData;
}



#[openapi]
#[get("/getFormListByProcessId/<processId>")]
pub fn getFormListByProcessId(processId: &str) -> Json<Process> {
    let result = processGetProcessByProcessId(processId);
    let rerturnData = match result {
        Ok(data) => Json(data),
        Err(_) => Json(Process::new()),
    };

    return rerturnData;
}





#[openapi]
#[get("/getFieldListByFormId/<formId>")]
pub fn getFieldListByFormId(formId: &str) -> Json<Form> {
    let result = processGetFormByFormId(formId);
    let rerturnData = match result {
        Ok(data) => Json(data),
        Err(_) => Json(Form::new()),
    };

    return rerturnData;
}



#[openapi]
#[get("/getProcessTemplateList")]
pub fn getProcessTemplateList() -> String {

    processGetProcessTemplateList()

    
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

