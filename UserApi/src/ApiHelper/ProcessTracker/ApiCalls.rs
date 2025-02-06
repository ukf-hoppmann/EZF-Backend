use Infrastructure::Datasource;
use UseCases::Requests::LoadFileRequest::LoadFileRequest;




pub(crate) fn processGetPatientList(dataOption: &str) {

    println!("DataResource: {:?}", dataOption);

    let protocol = format!("PatientList|CoreDataRepo|{}" , dataOption);
 
    let resource = dataOption.split("=").collect::<Vec<&str>>()[0];
    let mut datasource;
    if(resource == "file") {
        datasource = Datasource::File::File::new(Box::new(
            LoadFileRequest::Build(
                rootpath,
                &protocol
            )
        ))
    } else if (resource == "sql") {
        
    }





}