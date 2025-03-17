use super::TempHelper::{Form, Patient, Process};
use anyhow::Result;
use std::{
    fs::File,
    io::{Error, ErrorKind, Read},
};
use Entities::{
    Data::PatientCore::PatientCore,
    Interfaces::{KindOfDataAccessType, KindOfRepoType, KindOfUserFunction},
    Repositories::CoreDataRepository::CoreDataRepository,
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

    let responseResult = UseCases::ApplySeqManager(None, &protocol, BuildOperationHandler);
    if let Ok(response) = responseResult.as_ref() {
        if let Some(json) = response.getRepository().to_json() {
            let coredataResult = serde_json::from_str::<CoreDataRepository>(&json);
            if let Ok(coredata) = coredataResult.as_ref() {
                let returnData = coredata
                    .molgenDbData
                    .iter()
                    .map(|datum| datum.downcast_ref::<PatientCore>().unwrap().clone())
                    .collect::<Vec<PatientCore>>();

                return Ok(returnData);
            }
        }
    }

    return Err(Error::from(ErrorKind::NotFound).into());
}

/*
    This function is used to process the get process list by piz from the Api endpoint
    It is the concrete implementation of the Api call
*/

pub(crate) fn processGetProcessListByPiz(_piz: &str) -> Result<Patient> {
    let path = format!("{}/TestData/ProcessManager/ProcessList.json", getRootDir());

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
    let path = format!("{}/TestData/ProcessManager/FormList.json", getRootDir());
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
    let path = format!("{}/TestData/ProcessManager/FieldList.json", getRootDir());
    let mut file = File::open(path)?;
    let mut contents = String::new();

    file.read_to_string(&mut contents)?;
    let form: Form = serde_json::from_str(&contents).unwrap();

    return Ok(form);
}

pub(crate) fn getRootDir() -> String {
    // let ref rootpath = std::env::current_dir()
    //         .unwrap()
    //         .parent()
    //         .unwrap()
    //         .to_path_buf()
    //         .to_string_lossy()
    //         .to_string();

    let rootpath = "/Users/hoppmann/Documents/GitHub/EZF-Backend".to_string();
    // let rootpath = "/Users/jonas/Projects/eazyfindings/EZF-Backend".to_string();
    return rootpath;
}
