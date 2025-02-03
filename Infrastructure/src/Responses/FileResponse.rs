use Entities::Interfaces::IDataRepository::IDataRepository;
use UseCases::Interfaces::IResponse::IResponse;

/*
 * This struct represents the file response
 */
#[derive(Default)]
pub(crate) struct FileResponse {
    /*
     * This field is used to store the repository
     */
    pub(crate) repository: Option<Box<dyn IDataRepository>>,
}

/*
* This implementation is used to implement the Load struct
*/
impl IResponse for FileResponse {
    /*
     * This function is used to get the repository
     */
    fn getRepository(&self) -> &dyn IDataRepository {
        let response = self.repository.as_ref().unwrap();
        response.as_ref()
    }
}
