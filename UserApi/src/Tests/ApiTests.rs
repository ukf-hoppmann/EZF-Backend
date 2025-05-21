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

        // let ret = processGetProcessTemplateList();
        // let ret = processGetProcessListByPatientId(_patientId);
        // let ret = processGetProcessByProcessId(Some(_patientId), _processId);
        let ret = processGetFormByFormId(_processValueId, _formId);
        // let ret = processGetFormByFormId(None, _processId, _formId);
        // let ret = processGetPatientList();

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
        // assert_eq!(response.status(), rocket::http::Status::Ok);
        println!("Response: {:#?}", response.into_string());
    }

    /*
       This test checks if the api is running
    */
    #[test]
    fn test_getTest() {
        let client = getClient();
        // let mut request = client.get(uri!(UiApi::getTest));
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

    /*
       This test starts the api
    */
    #[test]
    fn test_persistProcessForm() {
        // let form = Form {
        //     form_id: "e884a718-953d-4e25-a9ee-c47af221f3bd".to_string(),
        //     form_name: "05dfaea5-84f3-431c-8a15-6e5cae4af3c9".to_string(),
        //     form_position: 0,
        //     form_fields: Some(
        //         [
        //             Field {
        //                 field_id: "6e8620f8-c655-493d-8aa8-9d1d4edd0f09".to_string(),
        //                 field_name: "0bb7d37d-3a6e-4302-a5ea-ef13fbf4b12f".to_string(),
        //                 field_type: "bool".to_string(),
        //                 field_value: Null,
        //                 field_mandatory: true,
        //                 field_order: 0,
        //                 enum_values: None,
        //             },
        //             Field {
        //                 field_id: "9eb261fe-d917-43b1-9809-41167fcb047a",
        //                 field_name: "de7d2d6e-6672-4fdc-a687-56adc083ee55",
        //                 field_type: "date",
        //                 field_value: Null,
        //                 field_mandatory: true,
        //                 field_order: 1,
        //                 enum_values: None,
        //             },
        //             Field {
        //                 field_id: "8adac199-c815-46c3-ba8d-e3fe569aa43c",
        //                 field_name: "b1e2ff8d-6551-4a7e-8907-825e9fd0e361",
        //                 field_type: "date",
        //                 field_value: Null,
        //                 field_mandatory: false,
        //                 field_order: 2,
        //                 enum_values: None,
        //             },
        //             Field {
        //                 field_id: "8368648e-366c-47da-b175-3c9352e3da61",
        //                 field_name: "776cc0b3-8cc4-4283-b7f7-1c190c9ef360",
        //                 field_type: "integer",
        //                 field_value: Null,
        //                 field_mandatory: false,
        //                 field_order: 3,
        //                 enum_values: None,
        //             },
        //             Field {
        //                 field_id: "7d7fa28f-0622-40ec-80d9-aa7bcbdd1333",
        //                 field_name: "7b61da09-dcd9-4850-817b-6f0dabd437e1",
        //                 field_type: "enum",
        //                 field_value: Null,
        //                 field_mandatory: false,
        //                 field_order: 4,
        //                 enum_values: Some(
        //                     [
        //                         "0640fa12-000d-4b27-a5f4-13d2b07d16fb",
        //                         "b6976c3d-ab66-454e-a19c-3def7b9de095",
        //                         "f24b27e8-d94b-4d10-92af-6794adce6083",
        //                         "63d8d980-0cfa-41fe-9ac8-5952675ad8e8",
        //                         "1cd2ed2e-d8fe-41e8-869a-a2763aea70dc",
        //                     ],
        //                 ),
        //             },
        //             Field {
        //                 field_id: "481683d4-2b03-42c3-94a0-a765f976e630",
        //                 field_name: "ca1a5948-7292-427a-befc-98429a727474",
        //                 field_type: "enum",
        //                 field_value: Null,
        //                 field_mandatory: false,
        //                 field_order: 5,
        //                 enum_values: Some(
        //                     [
        //                         "f2f7c802-db78-4f68-870d-a31303d28a18",
        //                         "50372c4c-0034-4a7f-8451-d7d75a906489",
        //                         "ab63a629-e70f-474c-b7cb-b5e74cde9e23",
        //                         "aec21391-ee0d-4bcc-9de2-1b4f54557fad",
        //                         "f15e9be7-3f3e-4687-ad3d-89f2c67e6f6e",
        //                     ],
        //                 ),
        //             },
        //             Field {
        //                 field_id: "3f83ad54-1f47-4042-ba9c-8551a3c707ac",
        //                 field_name: "cfd42dde-0a73-42ff-b8e4-8d65c15b2561",
        //                 field_type: "float",
        //                 field_value: Null,
        //                 field_mandatory: false,
        //                 field_order: 6,
        //                 enum_values: None,
        //             },
        //         ],
        //     ),
        // }
    }
}
