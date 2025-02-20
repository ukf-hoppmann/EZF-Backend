use std::io::{Error, ErrorKind};
use Entities::{
    Data::PatientCore::PatientCore, Repositories::CoreDataRepository::CoreDataRepository,
};
use Infrastructure::Datasource;
use UseCases::Requests::LoadFileRequest::LoadFileRequest;

/*
    This function is used to process the get patient list from the Api endpoint
    It is the concrete implementation of the Api call
*/
pub(crate) fn processGetPatientList() -> anyhow::Result<Vec<PatientCore>> {
    let ref rootpath = "/Users/hoppmann/Documents/GitHub/EZF-Backend".to_string();
    let dataResource = format!(
        "files={}/TestData/PatientCoreJSON/PatientCore*.json",
        rootpath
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
        let response = UseCases::ApplySeqManager(operation);

        if let Ok(dataRepo) = response {
            let dataRepo = dataRepo
                .getRepository()
                .convert()
                .downcast_ref::<CoreDataRepository>()
                .unwrap();

            let returnData = dataRepo
                .molgenDbData
                .iter()
                .map(|datum| {
                    datum
                        .convert()
                        .downcast_ref::<PatientCore>()
                        .unwrap()
                        .clone()
                })
                .collect::<Vec<PatientCore>>();

            return Ok(returnData);
        }
    }

    return Err(Error::from(ErrorKind::NotFound).into());
}
