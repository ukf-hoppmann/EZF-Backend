#[cfg(test)]

mod tests {
    use crate::{ApiHelper::ApiStartUp, Tests::ApiTestHelper};


    
    /*
        This test checks if the api is running
     */
    #[test]
    fn test_getTest() {

        let client = ApiTestHelper::getClient();
        let response = client.get("/test").dispatch();

        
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