use super::TempHelper::{Form, Patient, Process};
use anyhow::Result;
use std::{
    fs::File,
    io::{Error, ErrorKind, Read},
};
use Common::Helper::Functions::getHomeDir;
use Entities::{
    Data::PatientCore::PatientCore,
    Interfaces::{KindOfDataAccessType, KindOfRepoType, KindOfUserFunction},
};
use Infrastructure::{
    BuildOperationHandler,
    Datasource::{KindOfDatabase, QueryType},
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
            QueryType::QueryPatientlist.to_string()
        ),
    )
    .build();

    let responseResult = UseCases::ApplyPatientManager(None, &protocol, BuildOperationHandler);
    if let Ok(response) = responseResult.as_ref() {
        if let Ok(json) = response.getRepository().to_json(true) {
            let patientsResult = serde_json::from_str::<Vec<PatientCore>>(&json)?;
            return Ok(patientsResult);
        }
        // if let Ok(json) = response.getRepository().to_json(false) {
        //     let coredataResult = serde_json::from_str::<CoreDataRepository>(&json);
        //     if let Ok(coredata) = coredataResult.as_ref() {
        //         let returnData = coredata
        //             .molgenDbData
        //             .iter()
        //             .map(|datum| datum.downcast_ref::<PatientCore>().unwrap().clone())
        //             .collect::<Vec<PatientCore>>();

        //         return Ok(returnData);
        //     }
        // }
    }

    return Err(Error::from(ErrorKind::NotFound).into());
}

/*
    This function is used to process the get process list by piz from the Api endpoint
    It is the concrete implementation of the Api call
*/

pub(crate) fn processGetProcessListByPiz(_piz: &str) -> Result<Patient> {
    let path = format!("{}/TestData/ProcessManager/ProcessList.json", getHomeDir());

    println!("Path: {:?}", path);
    let mut file = File::open(path)?;
    let mut contents = String::new();

    file.read_to_string(&mut contents)?;
    let patient: Patient = serde_json::from_str(&contents).unwrap();

    return Ok(patient);
}

/*
    This function is used to process the get process by process id from the Api endpoint
    It is the concrete implementation of the Api call
*/

pub(crate) fn processGetProcessByProcessId(_id: &str) -> Result<Process> {
    let path = format!("{}/TestData/ProcessManager/FormList.json", getHomeDir());
    let mut file = File::open(path)?;
    let mut contents = String::new();

    file.read_to_string(&mut contents)?;
    let process: Process = serde_json::from_str(&contents).unwrap();

    return Ok(process);
}

/*
    This function is used to process the get form by form id from the Api endpoint
    It is the concrete implementation of the Api call
*/

pub(crate) fn processGetFormByFormId(_id: &str) -> Result<Form> {
    let path = format!("{}/TestData/ProcessManager/FieldList.json", getHomeDir());
    let mut file = File::open(path)?;
    let mut contents = String::new();

    file.read_to_string(&mut contents)?;
    let form: Form = serde_json::from_str(&contents).unwrap();

    return Ok(form);
}




pub(crate) fn processGetProcessTemplateList() -> String {
    let protocol = ProtocolBuilder::new(
        KindOfUserFunction::PROCESSLISTTEMPLATES,
        KindOfRepoType::COREDATAREPO,
        KindOfDataAccessType::DATABASE,
        KindOfOperation::Load,
        &format!("{}|*", KindOfDatabase::MolgenDB.to_string()),
    )
    .build();

    let mut output = String::default();
    let response = UseCases::ApplyPatientManager(None, &protocol, BuildOperationHandler);
    if let Ok(response) = response.as_ref() {
        if let Ok(json) = response.getRepository().to_json(true) {
            let patientResult =
                serde_json::from_str::<Vec<Entities::Data::PatientProcess::Process>>(&json);
            if let Ok(processes) = patientResult.as_ref() {
                output = serde_json::to_string::<Vec<Entities::Data::PatientProcess::Process>>(
                    &processes,
                )
                .unwrap();
            }
            else {
                output = patientResult.err().unwrap().to_string();
            }
        }
    }

    output

}