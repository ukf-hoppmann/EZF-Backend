use function_name::named;
use Entities::{
    Interfaces::IDataRepository::IDataRepository, Repositories::ErrorRepository::ErrorRepository,
};
use UseCases::Interfaces::IResponse::IResponse;

/*
 * This struct represents the database response
 */
#[repr(C)]
#[derive(Default)]
pub struct ErrorResponse {
    /*
     * This field is used to store the repository
     */
    pub repository: Option<Box<dyn IDataRepository>>,
}

/*
* This implementation is used to implement the Load struct
*/
impl IResponse for ErrorResponse {
    /*
     * This function is used to get the repository
     */
    fn getRepository(&self) -> &dyn IDataRepository {
        let response = self.repository.as_ref().unwrap();
        response.as_ref()
    }
}

impl ErrorResponse {
    #[named]
    pub fn build<T>(error: &T, detail: Option<&T>) -> Self
    where
        T: ToString,
    {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("ErrorResponse::".to_string() + function_name!())],
        );

        let mut this = ErrorResponse::default();
        let error = error.to_string();
        let detail = detail.map(|d| d.to_string());
        this.repository = Some(Box::new(ErrorRepository::new(&error, detail.as_ref())));
        this
    }
}
