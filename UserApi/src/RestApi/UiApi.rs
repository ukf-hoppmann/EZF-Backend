
use rocket::{form, get, options, post, serde::json::Json};
use rocket_okapi::openapi;
use Entities::Data::{PatientCore::PatientCore, PatientProcess::{Form, PatientProcesses, Process}};

use crate::ApiHelper::ApiCalls::{processGetFormByFormId, processGetFormListByProcessId, processGetPatientList, processGetProcessListByPiz, processGetProcessTemplateList};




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
    // println!("ReturnData: {:?}", returnData);
    return returnData;
}




/*
    This Api endpoint is used to get the process list basded on the piz of the corresponging patient
*/
#[openapi]
#[get("/getProcessListByPiz/<piz>")]
pub fn getProcessListByPiz(piz: &str) -> Json<PatientProcesses> {
    let result = processGetProcessListByPiz(piz);
    let rerturnData = match result {
        Ok(data) => Json(data),
        Err(_) => Json(PatientProcesses::default()),
    };

    // println!("ReturnData: {:?}", rerturnData);

    return rerturnData;
}



#[openapi]
#[get("/getFormListByProcessId/<processId>")]
pub fn getFormListByProcessId(processId: &str) -> Json<Process> {
    let result = processGetFormListByProcessId(processId);
    let rerturnData = match result {
        Ok(data) => Json(data),
        Err(_) => Json(Process::default()),
    };

    return rerturnData;
}





#[openapi]
#[get("/getFieldListByFormId/<processId>/<formId>")]
pub fn getFieldListByProcessIdAndFormId(processId: &str, formId: &str) -> Json<Form> {
    let result = processGetFormByFormId(None, processId, formId);
    println!("Result: {:?}", result);
    let rerturnData = match result {
        Ok(data) => Json(data),
        Err(_) => Json(Form::default()),
    };

    return rerturnData;
}



#[openapi]
#[get("/getProcessTemplateList")]
pub fn getProcessTemplateList() -> Json<Vec<Process>> {

    let result = processGetProcessTemplateList();
    let returnValue = match result {
        Ok(data) => data,
        Err(_) => Vec::new(),
    };

    Json(returnValue)
    
}




#[openapi]
#[post("/persistProcessForm/<patId>/<procId>", format="json", data="<form>")]
pub fn persistProcessForm(patId: String, procId: String, form: Json<Form>) -> Json<bool> {


    println!("Received form for patient ID: {}, process ID: {}", patId, procId);
    let form_data: Form = form.into_inner();
    println!("{:#?}", form_data);

    Json(true)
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

