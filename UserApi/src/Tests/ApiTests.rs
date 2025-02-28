#[cfg(test)]

mod tests {
    use rocket::uri;

    use crate::{
        ApiHelper::{
            ApiStartUp,
            ProcessTracker::ApiCalls::{
                processGetFormByFormId, processGetProcessByProcessId, processGetProcessListByPiz,
            },
        },
        RestApi::UiApi::{self},
        Tests::ApiTestHelper,
    };

    #[test]
    fn misc() {
        // let ret = processGetProcessListByPiz("123");
        // let ret = processGetProcessByProcessId("123");
        let ret = processGetFormByFormId("123");

        println!("ReturnData: {:?}", ret);
    }

    // GKO !! not compilable !!
    // #[test]
    // fn test_getProcessById() {
    //     let client = ApiTestHelper::getClient();
    //     let process_id = "123";
    //     let mut request = client.get(uri!(UiApi::getProcessByProcessId(process_id)));
    //     request = ApiTestHelper::prepareHeader(request);
    //     let response = request.dispatch();

    //     println!("Response: {:?}", response.status());
    //     assert_eq!(response.status(), rocket::http::Status::Ok);
    //     println!("Response: {:#?}", response.into_string());
    // }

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
        let ref rootpath = std::env::current_dir()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf()
            .to_string_lossy()
            .to_string();

        let client = ApiTestHelper::getClient();
        let dataResource = format!(
            "files={}/TestData/PatientCoreJSON/PatientCore*.json",
            rootpath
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
