#[cfg(test)]

mod tests {
    use rocket::uri;

    use crate::{ApiHelper::{ApiStartUp, RequestGuards::ApiKey::ApiKey}, RestApi::UiApi::{self, getPatientList}, Tests::ApiTestHelper};


    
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
        let dataResource = format!("files={}/TestData/PatientCoreJSON/PatientCore*.json", rootpath);
        let mut request = client.get(uri!(UiApi::getPatientList(dataResource)));
        request = ApiTestHelper::prepareHeader(request);
        let response = request.dispatch();

        println!("Response: {:?}", response.status());
        assert_eq!(response.status(), rocket::http::Status::Ok);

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