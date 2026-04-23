//! # ApiTests Module
//!
//! This module contains integration and unit tests for the UserApi REST API.
//! It uses Rocket's local client to simulate HTTP requests and test API endpoints, as well as
//! directly invokes internal logic for protocol and process handling.
//!
//! ## Helper Functions
//! - `getClient`: Initializes and returns a Rocket test client with the configured routes and settings.
//! - `prepareHeader`: Adds standard headers (such as the API key) to a request for authentication.
//!
//! ## Tests
//! - `misc`: Tests the protocol builder and patient manager logic for loading process data by process ID.
//! - `test_ApiCalls`: Tests the `processGetFormByFormId` API call and prints the returned JSON data.
//! - `test_getProcessListByPiz`: Sends a GET request to `/getProcessListByIdTest` with query parameters and prints the response.
//! - `test_getTest`: Checks if the `/test` endpoint is running and returns HTTP 200 OK.
//! - `test_loadPatientList`: Sends a GET request to `/getPatientListTest` and asserts that the response is HTTP 200 OK.
//!
//! ## Usage
//! These tests are intended to be run with `cargo test` and require the appropriate API and database setup.
//! They provide coverage for both internal logic and external API endpoints.
#[cfg(test)]
mod tests {
    use crate::ApiHelper::{ ApiCalls::processGetFormByFormId, ApiStartUp };
    use Common::Helper::Functions::create_recursive_pattern;
    use rocket::serde::json::Json;
    use rocket::{ http::Header, local::blocking::{ Client, LocalRequest } };
    use Entities::{
        Data::ProcessCore::Process,
        Interfaces::{ KindOfDataAccessType, KindOfRepoType, KindOfUserFunction },
    };
    use Infrastructure::{ BuildOperationHandler, Datasource::{ KindOfDatabase, QueryType } };
    use UseCases::{ Operation::KindOfOperation, Protocol::Builder::ProtocolBuilder };

    const USER_IDENT: &'static str = "test_generator";

    fn getClient() -> Client {
        let rocketConfig = ApiStartUp::prepareRocketConfig();
        let rocketRoutes = ApiStartUp::prepareRocketRoutes();
        let rocket = ApiStartUp::preapreRocketRestApi(rocketConfig, rocketRoutes);
        let client = Client::tracked(rocket).unwrap();
        client
    }

    /*
        This function prepares the header for the request
        It returns a request
        It adds standard headers to the request like the api key
    */

    fn prepareHeader(mut request: LocalRequest) -> LocalRequest {
        request.add_header(Header::new("x-api-key", "1234"));
        request
    }

    #[test]
    fn misc() {
        let processId = "c14ca032-aed6-43d5-b190-1854a0c8e262";
        let database = KindOfDatabase::MolgenDB.to_string();
        let protocol = ProtocolBuilder::new(
            KindOfUserFunction::FORMLISTBYPROCESSID,
            KindOfRepoType::COREDATAREPO,
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Load,
            &format!(
                "{}|{}",
                database,
                format!(
                    "*;{}:{}",
                    processId,
                    QueryType::QueryFormListByProcessIdResultData.to_string()
                )
            )
        ).build();

        let mut returnValue = Process::default();

        let response = UseCases::ApplyPatientManager(
            USER_IDENT,
            &database,
            None,
            &protocol,
            BuildOperationHandler
        );

        if let Ok(response) = response.as_ref() {
            if response.hasRepository() {
                if let Ok(json) = response.getRepository().to_json(true) {
                    let processResult = serde_json::from_str::<Vec<Process>>(&json);
                    if let Ok(processes) = processResult.as_ref() {
                        if processes.len() > 0 {
                            returnValue = processes[0].clone();
                        }
                    }
                }
            }
        }

        println!("{:#?}", returnValue);
    }

    #[test]
    fn test_ApiCalls() {
        let _processValueId = "31DF6543-059F-4B13-A358-5A1D367A7CEE";
        let _patientId = "2755f677-63e6-456a-a1e6-98b917bd81a0";
        let _processId = "c14ca032-aed6-43d5-b190-1854a0c8e262";
        let _formId = "e884a718-953d-4e25-a9ee-c47af221f3bd";

        let ref recursive_pattern = create_recursive_pattern((true, true));

        let ret = processGetFormByFormId(
            USER_IDENT,
            _processValueId,
            _formId,
            false,
            recursive_pattern
        );

        println!("ReturnData: {:#?}", Json(ret));
    }

    #[test]
    fn test_getProcessListByPiz() {
        let client = getClient();
        let dataResource = "template=false&pid=123";

        println!("DataResource: {:?}", dataResource);
        let uri = format!("/getProcessListByIdTest?{}", dataResource);

        let mut request = client.get(uri);
        request = prepareHeader(request);
        let response = request.dispatch();

        println!("Response: {:?}", response.status());
        println!("Response: {:#?}", response.into_string());
    }

    /*
       This test checks if the api is running
    */
    #[test]
    fn test_getTest() {
        let client = getClient();
        let mut request = client.get("/test");
        request = prepareHeader(request);
        let response = request.dispatch();

        assert_eq!(response.status(), rocket::http::Status::Ok);
    }

    #[test]
    fn test_loadPatientList() {
        let client = getClient();
        let dataResource = "table=patients";

        println!("DataResource: {:?}", dataResource);
        let uri = format!("/getPatientListTest?{}", dataResource);

        let mut request = client.get(uri);
        request = prepareHeader(request);
        let response = request.dispatch();

        println!("Response: {:?}", response.status());
        assert_eq!(response.status(), rocket::http::Status::Ok);
        println!("Response: {:#?}", response.into_string());
    }
}
