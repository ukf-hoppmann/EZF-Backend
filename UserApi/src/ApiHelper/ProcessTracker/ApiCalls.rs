use std::io::{Error, ErrorKind};

use Entities::{Data::PatientCore::PatientCore, Repositories::CoreDataRepository::CoreDataRepository};
use Infrastructure::Datasource;
use UseCases::Requests::LoadFileRequest::LoadFileRequest;


/*
    This function is used to process the get patient list from the Api endpoint
    It is the concrete implementation of the Api call
*/
pub(crate) fn processGetPatientList(dataOption: &str) -> anyhow::Result<Vec<PatientCore>> {

    let protocol = format!("PatientList|CoreDataRepo|{}", dataOption);

    let resource = dataOption.split("=").collect::<Vec<&str>>()[0];
    let mut datasource: Option<Box<Datasource::File::File>> = None;
    
    if resource == "file" {
        datasource = Some(Box::new(
        Datasource::File::File::new(Box::new(LoadFileRequest::Build(
            None, 
            &protocol
        )))));


    } else if resource == "sql" {
        println!("SQL not implemented yet");
    }

    if let Some(datasource) = datasource {
        let operation = UseCases::BuildOperation(datasource);
        let response = UseCases::ApplySeqManager(operation);

        if let Ok(dataRepo) = response {
            let dataRepo = dataRepo.getRepository().convert().downcast_ref::<CoreDataRepository>().unwrap();
    
            let returnData = dataRepo.molgenDbData
                .iter().map(|datum| datum.convert().downcast_ref::<PatientCore>().unwrap().clone()).collect::<Vec<PatientCore>>();

            return Ok(returnData);
        }
    }

    return Err(Error::from(ErrorKind::NotFound).into());
}
