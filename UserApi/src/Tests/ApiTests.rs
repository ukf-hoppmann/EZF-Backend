#[cfg(test)]

mod tests {
    use rocket::uri;

    use crate::{ApiHelper::ApiStartUp, Tests::ApiTestHelper, RestApi::UiApi};


    
    /*
        This test checks if the api is running
     */
    #[test]
    fn test_getTest() {

        let client = ApiTestHelper::getClient();
        let mut request = client.get(uri!(UiApi::getTest));
        request = ApiTestHelper::prepareHeader(request);
        let response = request.dispatch();

        assert_eq!(response.status(), rocket::http::Status::Ok);

    }



    #[test]
    fn test_loadPatientList_test() {

        let client = ApiTestHelper::getClient();
        let mut request = client.get(uri!(UiApi::getTest2));
        request = ApiTestHelper::prepareHeader(request);
        let response = request.dispatch();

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