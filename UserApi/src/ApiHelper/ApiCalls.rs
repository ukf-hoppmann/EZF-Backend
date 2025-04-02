use std::{
    fs::File,
    io::{ErrorKind, Read},
};

use anyhow::Result;
use base64::{engine::general_purpose, Engine};
use rocket::serde::json::{self, Json};
use Common::Helper::Functions::getHomeDir;
use Entities::{
    Data::{
        PatientCore::PatientCore,
        PatientProcess::{Form, PatientProcesses, Process},
    },
    Interfaces::{IData::IData, KindOfDataAccessType, KindOfRepoType, KindOfUserFunction},
};
use Infrastructure::{
    BuildOperationHandler,
    Datasource::{KindOfDatabase, QueryType, WriteToDBType},
};
use UseCases::{Operation::KindOfOperation, Protocol::Builder::ProtocolBuilder};

/*
    This function is used to process the get patient list from the Api endpoint
    It is the concrete implementation of the Api call
*/
pub(crate) fn processGetPatientList() -> Result<Vec<PatientCore>> {
    let protocol = ProtocolBuilder::new(
        KindOfUserFunction::PATIENTLIST,
        KindOfRepoType::COREDATAREPO,
        KindOfDataAccessType::DATABASE,
        KindOfOperation::Load,
        &format!(
            "{}|{}",
            KindOfDatabase::MolgenDB.to_string(),
            QueryType::QueryPatientListResultData.to_string()
        ),
    )
    .build();

    let mut returnValue = Err(std::io::Error::from(ErrorKind::NotFound).into());
    let responseResult = UseCases::ApplyPatientManager(None, &protocol, BuildOperationHandler);
    if let Ok(response) = responseResult.as_ref() {
        if let Ok(json) = response.getRepository().to_json(true) {
            let patientsResult = serde_json::from_str::<Vec<PatientCore>>(&json)?;
            returnValue = Ok(patientsResult);
        }
    }

    returnValue
}

/*
    This function is used to process the get process list by piz from the Api endpoint
    It is the concrete implementation of the Api call
*/

pub(crate) fn processGetProcessListByPatientId(patientId: &str) -> Result<Vec<Process>> {

    let protocol = ProtocolBuilder::new(
        KindOfUserFunction::PROCESSLISTBYPATIENTID,
        KindOfRepoType::COREDATAREPO,
        KindOfDataAccessType::DATABASE,
        KindOfOperation::Load,
        &format!(
            "{}|{}",
            KindOfDatabase::MolgenDB.to_string(),
            patientId
        ),
    )
    .build();

    let mut returnValue: Result<Vec<Process>> =
        Err(std::io::Error::from(ErrorKind::NotFound).into());

    let response = UseCases::ApplyPatientManager(None, &protocol, BuildOperationHandler);
    if let Ok(response) = response.as_ref() {
        if let Ok(json) = response.getRepository().to_json(true) {
            let patientResult = serde_json::from_str::<Vec<Process>>(&json);
            if let Ok(processes) = patientResult.as_ref() {
                returnValue = Ok(processes.clone());
            }
        }
    }


    returnValue

    // let path = format!("{}/TestData/ProcessManager/ProcessList.json", getHomeDir());

    // println!("Path: {:?}", path);
    // let mut file = File::open(path)?;
    // let mut contents = String::new();

    // file.read_to_string(&mut contents)?;
    // let patient: PatientProcesses = serde_json::from_str(&contents).unwrap();

    // return Ok(patient);
}

/*
    This function is used to process the get process by process id from the Api endpoint
    It is the concrete implementation of the Api call
*/

pub(crate) fn processGetFormListByProcessId(processId: &str) -> Result<Process> {
    let protocol = ProtocolBuilder::new(
        KindOfUserFunction::FORMLISTBYPROCESSID,
        KindOfRepoType::COREDATAREPO,
        KindOfDataAccessType::DATABASE,
        KindOfOperation::Load,
        &format!(
            "{}|{}",
            KindOfDatabase::MolgenDB.to_string(),
            format!(
                "{}:{}",
                processId,
                QueryType::QueryFormListResultData.to_string(),
                // QueryType::QueryPatientProcessFormFields.to_string(),
            )
        ),
    )
    .build();

    let mut returnValue = Err(std::io::Error::from(ErrorKind::NotFound).into());

    let response = UseCases::ApplyPatientManager(None, &protocol, BuildOperationHandler);

    if let Ok(response) = response.as_ref() {
        if let Ok(json) = response.getRepository().to_json(true) {
            let processResult = serde_json::from_str::<Vec<Process>>(&json);
            if let Ok(processes) = processResult.as_ref() {
                if processes.len() > 0 {
                    returnValue = Ok(processes[0].clone());
                }
            }
        }
    }

    returnValue
}

/*
    This function is used to process the get form by form id from the Api endpoint
    It is the concrete implementation of the Api call
*/

pub(crate) fn processGetFormByFormId(patientId: Option<&str>, processId: &str, formId: &str) -> Result<Form> {
    

    let patId: &str = match patientId {
        Some(patId) => patId,
        None => "*",
    };


    let protocol = ProtocolBuilder::new(
        KindOfUserFunction::FORMFIELDSBYFORMID,
        KindOfRepoType::COREDATAREPO,
        KindOfDataAccessType::DATABASE,
        KindOfOperation::Load,
        &format!(
            "{}|{}",
            KindOfDatabase::MolgenDB.to_string(),
            format!(
                "{};{};{}:{}:{}",
                patId,
                processId,
                formId,
                QueryType::QueryFormListResultData.to_string(),
                QueryType::QueryFieldListResultData.to_string(),
            )
        ),
    )
    .build();

    let mut returnValue = Err(std::io::Error::from(ErrorKind::NotFound).into());
    let response = UseCases::ApplyPatientManager(None, &protocol, BuildOperationHandler);
    if let Ok(response) = response.as_ref() {
        if let Ok(json) = response.getRepository().to_json(true) {
            let formResult = serde_json::from_str::<Vec<Form>>(&json);
            if let Ok(form) = formResult.as_ref() {
                if form.len() > 0 {
                    returnValue = Ok(form[0].clone());
                }
            }
        }
    }

    returnValue
}

pub(crate) fn processGetProcessTemplateList() -> Result<Vec<Process>> {
    let protocol = ProtocolBuilder::new(
        KindOfUserFunction::PROCESSLISTTEMPLATES,
        KindOfRepoType::COREDATAREPO,
        KindOfDataAccessType::DATABASE,
        KindOfOperation::Load,
        &format!("{}|*", KindOfDatabase::MolgenDB.to_string()),
    )
    .build();

    let mut returnValue: Result<Vec<Process>> =
        Err(std::io::Error::from(ErrorKind::NotFound).into());

    let response = UseCases::ApplyPatientManager(None, &protocol, BuildOperationHandler);
    if let Ok(response) = response.as_ref() {
        if let Ok(json) = response.getRepository().to_json(true) {
            let patientResult = serde_json::from_str::<Vec<Process>>(&json);
            if let Ok(processes) = patientResult.as_ref() {
                returnValue = Ok(processes.clone());
            }
        }
    }

    returnValue
}





/*
    
*/

pub(crate) fn processPersistProcessForm(patientId: String, processId: String, form: Form) -> bool {

    let mut result = false;
    if let Ok(formAsJson) = form.to_json() {
        let protocol = ProtocolBuilder::new(
            KindOfUserFunction::FORMBYPATIENTID, 
            KindOfRepoType::RESULTREPO, 
            KindOfDataAccessType::DATABASE, 
            KindOfOperation::Save, 
            &format!(
                "{}|{}",
                KindOfDatabase::MolgenDB.to_string(),
                format!(
                    "{};{};{}:{}",
                    patientId,
                    processId,
                    general_purpose::STANDARD.encode(formAsJson),
                    WriteToDBType::InsertOrUpdateFormValues.to_string(),
                )
            )
        ).build();


        let response = UseCases::ApplyPatientManager(None, &protocol, BuildOperationHandler);
        if let Ok(response) = response.as_ref() {
            if let Ok(json) = response.getRepository().to_json(true) {
                if let Ok(_) = serde_json::from_str::<Entities::Data::Result::ResultData>(&json){
                    result = true
                } 
            }
        }

    }

    result
}