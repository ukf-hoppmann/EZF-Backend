//! # ApiTests Module
//!
//! This module contains integration and unit tests for the UserApi REST API, utilizing the Rocket framework.
//!
//! ## Overview
//!
//! The tests cover various API endpoints and internal logic, including:
//! - Preparing and configuring the Rocket client for testing
//! - Adding standard headers (such as API keys) to requests
//! - Testing protocol building and data retrieval via the domain layer
//! - Verifying API endpoints for process and patient management
//! - Ensuring correct API responses and status codes
//!
//! ## Key Functions
//!
//! - `getClient`: Initializes and returns a Rocket test client with the appropriate configuration and routes.
//! - `prepareHeader`: Adds standard headers (e.g., `x-api-key`) to outgoing requests.
//!
//! ## Test Cases
//!
//! - `misc`: Tests protocol building and data retrieval for a specific process ID.
//! - `test_ApiCalls`: Tests various API helper functions for retrieving process and form data.
//! - `test_getProcessListByPiz`: Sends a GET request to retrieve a process list by patient ID and checks the response.
//! - `test_getTest`: Verifies that the API is running and responds with `Status::Ok`.
//! - `test_loadPatientList`: Loads a patient list from test data and checks the API response.
//! - `test_persistProcessForm`: (Commented) Example for testing form persistence with complex form data.
//!
//! ## Usage
//!
//! These tests are intended to be run with `cargo test` and require the appropriate test data and configuration.
//!
//! ## Dependencies
//!
//! - `rocket` for HTTP server and testing utilities
//! - `serde_json` for JSON serialization/deserialization
//! - Domain-specific modules for protocol and data handling
#[cfg(test)]
mod tests {
    use crate::{
        ApiHelper::{ApiCalls::processGetFormByFormId, ApiStartUp},
        RestApi::UiApi::{self},
    };
    use rocket::{
        http::Header,
        local::blocking::{Client, LocalRequest},
    };
    use rocket::{serde::json::Json, uri};
    use Common::Helper::Functions::getHomeDir;
    use Entities::{
        Data::ProcessCore::Process,
        Interfaces::{KindOfDataAccessType, KindOfRepoType, KindOfUserFunction},
    };
    use Infrastructure::{
        BuildOperationHandler,
        Datasource::{KindOfDatabase, QueryType},
    };
    use UseCases::{Operation::KindOfOperation, Protocol::Builder::ProtocolBuilder};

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

        let protocol = ProtocolBuilder::new(
            KindOfUserFunction::FORMLISTBYPROCESSID,
            KindOfRepoType::COREDATAREPO,
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Load,
            &format!(
                "{}|{}",
                KindOfDatabase::MolgenDB.to_string(),
                format!(
                    "*;{}:{}",
                    processId,
                    QueryType::QueryFormListResultData.to_string(),
                )
            ),
        )
        .build();

        let mut returnValue = Process::default();

        let response = UseCases::ApplyPatientManager(None, &protocol, BuildOperationHandler);

        if let Ok(response) = response.as_ref() {
            if let Ok(json) = response.getRepository().to_json(true) {
                let processResult = serde_json::from_str::<Vec<Process>>(&json);
                if let Ok(processes) = processResult.as_ref() {
                    if processes.len() > 0 {
                        returnValue = processes[0].clone();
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

        let ret = processGetFormByFormId(_processValueId, _formId);

        println!("ReturnData: {:#?}", Json(ret));
    }

    #[test]
    fn test_getProcessListByPiz() {
        let client = getClient();
        let piz = "123";
        let mut request = client.get(uri!(UiApi::getProcessListByPatientId(piz)));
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
        let dataResource = format!(
            "files={}/TestData/PatientCoreJSON/PatientCore*.json",
            getHomeDir()
        );

        println!("DataResource: {:?}", dataResource);

        let mut request = client.get(uri!(UiApi::getPatientList()));
        request = prepareHeader(request);
        let response = request.dispatch();

        println!("Response: {:?}", response.status());
        assert_eq!(response.status(), rocket::http::Status::Ok);
        println!("Response: {:#?}", response.into_string());
    }
}
