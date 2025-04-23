use crate::ApiHelper::ApiCalls::{
    processGetFormByFormId, processGetPatientList, processGetProcessByPatientId,
    processGetProcessListByPatientId, processGetTemplateForm, processGetTemplateProcess,
    processGetTemplateProcessList, processPersistProcessForm,
};
use rocket::{get, options, post, serde::json::Json};
use rocket_okapi::openapi;
use Entities::Data::{FormData::Form, PatientCore::PatientCore, ProcessCore::Process};

//const REDIRECT_URI: &'static str = "https://localhost:443:8000/redirect";
//const CLIENT_ID: &'static str = "a2b23783-c0cb-48bc-98aa-ee5eb448d693";

#[options("/<_..>")]
pub fn all_options() {}

#[openapi]
#[get("/test")]
pub fn getTest() -> Json<bool> {
    Json(true)
}

//https://auth-adfs.uniklinik-freiburg.de/adfs/oauth2/authorize?client_id=a2b23783-c0cb-48bc-98aa-ee5eb448d693&response_type=id_token&redirect_uri=https://localhost/docs/redirect&response_mode=form_post&scope=openid&nonce=10356100

// #[openapi]
// #[post("/redirect", format = "json", data = "<data>")]
// pub fn redirect(data: Json<Value>) -> Json<String> {
//     Json("redirect".to_string())
// }

/*
    This Api endpoint is used to get the patient list
*/
#[openapi]
#[get("/getPatientList")]
pub fn getPatientList() -> Json<Option<Vec<PatientCore>>> {
    let result = processGetPatientList();
    let returnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    returnData
}

///////////////////////////////////////////
//////// Process related endpoints ////////
///////////////////////////////////////////

//////////////////////
//// Without patientId
#[openapi]
#[get("/getTemplateProcessList")]
pub fn getTemplateProcessList() -> Json<Option<Vec<Process>>> {
    let result = processGetTemplateProcessList();
    let returnValue = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    returnValue
}

#[openapi]
#[get("/getTemplateProcess/<processId>")]
pub fn getTemplateProcess(processId: &str) -> Json<Option<Process>> {
    let result = processGetTemplateProcess(processId);
    let rerturnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    rerturnData
}

#[openapi]
#[get("/getTemplateForm/<processId>/<formId>")]
pub fn getTemplateForm(processId: &str, formId: &str) -> Json<Option<Form>> {
    let result = processGetTemplateForm(processId, formId);
    let rerturnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    rerturnData
}

///////////////////
//// With patientId

#[openapi]
#[get("/getProcessListByPatientId/<patientId>")]
pub fn getProcessListByPatientId(patientId: &str) -> Json<Option<Vec<Process>>> {
    let result = processGetProcessListByPatientId(patientId);
    let returnValue = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };
    returnValue
}

#[openapi]
#[get("/getProcessByProcessValueId/<processValueId>")]
pub fn getProcessByProcessValueId(processValueId: &str) -> Json<Option<Process>> {
    let result = processGetProcessByPatientId(processValueId);
    let rerturnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    rerturnData
}

#[openapi]
#[get("/getFormByProcessValueId/<processValueId>/<formId>")]
pub fn getFormByProcessValueId(processValueId: &str, formId: &str) -> Json<Option<Form>> {
    let result = processGetFormByFormId(processValueId, formId);
    let rerturnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };

    rerturnData
}




/// Combined endpoints

#[openapi]
#[get("/getProcessById/<isTemplate>/<id>")]
pub fn getProcessById(isTemplate: bool, id: &str) -> Json<Option<Process>> {
    
    let result;
    if (isTemplate) {
        result = processGetTemplateProcess(id);
    } else {
        result = processGetProcessByPatientId(id);
    }
    
    let returnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };
    returnData
}



#[openapi]
#[get("/getFormById/<isTemplate>/<fetchId>/<formId>")]
pub fn getFormById(isTemplate: bool, fetchId: &str, formId: &str) -> Json<Option<Form>> {

    let result;
    if (isTemplate) {
        result = processGetTemplateForm(fetchId, formId);
    } else {
        result = processGetFormByFormId(fetchId, formId);
    }
    
    let returnData = match result {
        Ok(data) => Json(Some(data)),
        Err(_) => Json(None),
    };
    returnData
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



#[openapi]
#[post("/persistPatient", format = "json", data = "<patient>")]
pub fn persistPatient(patient: Json<PatientCore>) -> Json<bool> {
    // let patient_data: PatientCore = patient.into_inner();
    println!("Persisting patient: {:?}", patient);
    // let success = processGetPatientList();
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
