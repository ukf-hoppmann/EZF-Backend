use crate::ApiHelper::ApiCalls::{
    processGetFormByFormId, processGetPatientList, processGetProcessByPatientId,
    processGetProcessListByPatientId, processGetTemplateForm, processGetTemplateProcess,
    processGetTemplateProcessList, processPersistProcessForm,
};
use rocket::{get, options, post, serde::json::Json};
use rocket_okapi::openapi;
use Entities::Data::{FormData::Form, PatientCore::PatientCore, ProcessCore::Process};

#[options("/<_..>")]
pub fn all_options() {}

#[openapi]
#[get("/test")]
// pub fn getTest(_key: ApiKey) -> Json<bool>{
pub fn getTest() -> Json<bool> {
    Json(true)
}

/*
    This Api endpoint is used to get the patient list
*/
#[openapi]
#[get("/getPatientList")]
// pub fn getPatientList(_key: ApiKey, dataOption:  &str) -> Json<Vec<PatientCore>>{
pub fn getPatientList() -> Json<Vec<PatientCore>> {
    let result = processGetPatientList();
    let returnData = match result {
        Ok(data) => Json(data),
        Err(_) => Json(Vec::new()),
    };
    // println!("ReturnData: {:?}", returnData);
    return returnData;
}

///////////////////////////////////////////
//////// Process related endpoints ////////
///////////////////////////////////////////

//////////////////////
//// Without patientId
#[openapi]
#[get("/getTemplateProcessList")]
pub fn getTemplateProcessList() -> Json<Vec<Process>> {
    let result = processGetTemplateProcessList();
    let returnValue = match result {
        Ok(data) => data,
        Err(_) => Vec::new(),
    };

    Json(returnValue)
}

#[openapi]
#[get("/getTemplateProcess/<processId>")]
pub fn getTemplateProcess(processId: &str) -> Json<Process> {
    let result = processGetTemplateProcess(processId);
    let rerturnData = match result {
        Ok(data) => Json(data),
        Err(_) => Json(Process::default()),
    };

    return rerturnData;
}

#[openapi]
#[get("/getTemplateForm/<processId>/<formId>")]
pub fn getTemplateForm(processId: &str, formId: &str) -> Json<Form> {
    let result = processGetTemplateForm(processId, formId);
    println!("Result: {:?}", result);
    let rerturnData = match result {
        Ok(data) => Json(data),
        Err(_) => Json(Form::default()),
    };

    return rerturnData;
}

///////////////////
//// With patientId

#[openapi]
#[get("/getProcessListByPatientId/<patientId>")]
pub fn getProcessListByPatientId(patientId: &str) -> Json<Vec<Process>> {
    let result = processGetProcessListByPatientId(patientId);
    let returnValue = match result {
        Ok(data) => data,
        Err(_) => Vec::new(),
    };
    Json(returnValue)
}

#[openapi]
#[get("/getProcessByPatientId/<patientId>/<processId>")]
pub fn getProcessByPatientId(patientId: &str, processId: &str) -> Json<Process> {
    let result = processGetProcessByPatientId(patientId, processId);
    let rerturnData = match result {
        Ok(data) => Json(data),
        Err(_) => Json(Process::default()),
    };

    return rerturnData;
}

#[openapi]
#[get("/getFormByPatientId/<patientId>/<processId>/<formId>")]
pub fn getFormByPatientId(patientId: &str, processId: &str, formId: &str) -> Json<Form> {
    let result = processGetFormByFormId(patientId, processId, formId);
    println!("Result: {:?}", result);
    let rerturnData = match result {
        Ok(data) => Json(data),
        Err(_) => Json(Form::default()),
    };

    return rerturnData;
}

//////////////////////
//// persist endpoints

#[openapi]
#[post(
    "/persistProcessForm/<processValueId>/<patientId>/<processId>",
    format = "json",
    data = "<form>"
)]
pub fn persistProcessForm(
    processValueId: &str,
    patientId: &str,
    processId: &str,
    form: Json<Form>,
) -> Json<bool> {
    let form_data: Form = form.into_inner();
    let processValueId: Option<&str> = match processValueId.to_lowercase().as_str() {
        "null" => None,
        "none" => None,
        "undefined" => None,
        "empty" => None,
        _ => Some(processValueId),
    };
    let success = processPersistProcessForm(processValueId, patientId, processId, form_data);
    Json(success)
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
