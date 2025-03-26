#[cfg(test)]

mod tests {
    use rocket::{serde::json::Json, uri};
    use Common::Helper::Functions::getHomeDir;

    use crate::{
        ApiHelper::{
            ApiCalls::{processGetFormByFormId, processGetPatientList, processGetProcessByProcessId, processGetProcessListByPiz}, ApiStartUp
        },
        RestApi::UiApi::{self},
        Tests::ApiTestHelper,
    };

    #[test]
    fn misc() {
        // let ret = processGetProcessListByPiz("123");
        // let ret = processGetProcessByProcessId("c14ca032-aed6-43d5-b190-1854a0c8e262");
        let ret = processGetFormByFormId("c14ca032-aed6-43d5-b190-1854a0c8e262", "e884a718-953d-4e25-a9ee-c47af221f3bd");
        // let ret = processGetPatientList();



        println!("ReturnData: {:#?}", Json(ret));
    }

    #[test]
    fn test_getProcessListByPiz() {
        let client = ApiTestHelper::getClient();
        let piz = "123";
        let mut request = client.get(uri!(UiApi::getProcessListByPiz(piz)));
        request = ApiTestHelper::prepareHeader(request);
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
        let client = ApiTestHelper::getClient();
        // let mut request = client.get(uri!(UiApi::getTest));
        let mut request = client.get("/test");
        request = ApiTestHelper::prepareHeader(request);
        let response = request.dispatch();

        assert_eq!(response.status(), rocket::http::Status::Ok);
    }

    #[test]
    fn test_loadPatientList() {
        let client = ApiTestHelper::getClient();
        let dataResource = format!(
            "files={}/TestData/PatientCoreJSON/PatientCore*.json",
            getHomeDir()
        );

        println!("DataResource: {:?}", dataResource);

        let mut request = client.get(uri!(UiApi::getPatientList()));
        request = ApiTestHelper::prepareHeader(request);
        let response = request.dispatch();

        println!("Response: {:?}", response.status());
        assert_eq!(response.status(), rocket::http::Status::Ok);
        println!("Response: {:#?}", response.into_string());
    }

    /*
       This test starts the api
    */
    #[test]
    fn _00_start_api() {
        let thread = ApiStartUp::startApi();
        let _ = thread.unwrap().join();
    }
}
