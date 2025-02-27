use std::{fs::File, io::{Error, ErrorKind, Read}};
use anyhow::Result;
use rocket::serde::json::Json;
use Entities::{
    Data::PatientCore::PatientCore, Repositories::CoreDataRepository::CoreDataRepository,
};
use Infrastructure::Datasource;
use UseCases::Requests::LoadFileRequest::LoadFileRequest;

use super::TempHelper::{Form, Patient, Process};

/*
    This function is used to process the get patient list from the Api endpoint
    It is the concrete implementation of the Api call
*/
pub(crate) fn processGetPatientList() -> Result<Vec<PatientCore>> {
    let dataResource = format!(
        "files={}/TestData/PatientCoreJSON/PatientCore*.json",
        getRootDir()
    );

    let protocol = format!("PatientList|CoreDataRepo|{}", dataResource);
    let resource = dataResource.split("=").collect::<Vec<&str>>()[0];
    let mut datasource: Option<Box<Datasource::File::File>> = None;

    // Check if the resource is a file
    // if it is a file, then create a file datasource
    if resource == "files" {
        let request = Box::new(LoadFileRequest::Build(None, &protocol));
        datasource = Some(Box::new(Datasource::File::File::new(request)));

    // Check if the resource is a sql
    // if it is a sql, then create a sql datasource
    } else if resource == "sql" {
        println!("SQL not implemented yet");
    }

    // If the datasource is not None, then apply the sequence manager to the datasource and return the data
    if let Some(datasourceRef) = datasource {
        let operation = UseCases::BuildOperation(datasourceRef);
        let responseResult = UseCases::ApplySeqManager(operation);

        if let Ok(response) = responseResult {
            let jsonOption = response.getRepository().to_json();
            if let Some(json) = jsonOption.as_ref() {
                let coredataResult = serde_json::from_str::<CoreDataRepository>(json);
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

    return  Ok(patient);

}




/*
    This function is used to process the get process by process id from the Api endpoint
    It is the concrete implementation of the Api call
*/

pub(crate) fn processGetProcessByProcessId(id: &str) -> Result<Process> {

    let path = format!("{}/TestData/ProcessManager/FormList.json", getRootDir());
    let mut file = File::open(path)?;
    let mut contents = String::new();

    file.read_to_string(&mut contents)?;
    let process: Process = serde_json::from_str(&contents).unwrap();

    return  Ok(process);

}


/*
    This function is used to process the get form by form id from the Api endpoint
    It is the concrete implementation of the Api call
*/

pub(crate) fn processGetFormByFormId(id: &str) -> Result<Form> {

    let path = format!("{}/TestData/ProcessManager/FieldList.json", getRootDir());
    let mut file = File::open(path)?;
    let mut contents = String::new();

    file.read_to_string(&mut contents)?;
    let form: Form = serde_json::from_str(&contents).unwrap();

    return  Ok(form);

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
    return rootpath
}