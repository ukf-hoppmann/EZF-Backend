use std::io::{Error, ErrorKind};

use Entities::{
    Data::PatientCore::PatientCore, Interfaces::KindOfDataAccessType,
    Repositories::CoreDataRepository::CoreDataRepository,
};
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

    // Check if the resource is a file
    // if it is a file, then create a file datasource
    if resource.to_ascii_uppercase() == KindOfDataAccessType::FILES.to_string() {
        datasource = Some(Box::new(Datasource::File::File::new(Box::new(
            LoadFileRequest::Build(None, &protocol),
        ))));

    // Check if the resource are sql queries
    // if it is a sql, then create a sql datasource
    } else if resource.to_ascii_uppercase() == KindOfDataAccessType::QUERIES.to_string() {
        println!("SQL not implemented yet");
    }

    // If the datasource is not None, then apply the sequence manager to the datasource and return the data
    if let Some(datasource) = datasource {
        let operation = UseCases::BuildOperation(datasource);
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
