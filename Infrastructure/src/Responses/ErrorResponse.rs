/// Represents an error response containing an error repository.
///
/// This struct implements the [`IResponse`] trait and is used to encapsulate
/// error information in a standardized response format.
///
/// # Fields
///
/// * `repository` - A boxed dynamic reference to an [`IDataRepository`] implementation,
///   which stores the error data.
///
/// # Examples
///
/// ```rust
/// let response = ErrorResponse::build(&"An error occurred", Some(&"Detailed error message"));
/// assert!(response.hasRepository());
/// ```
///
/// # Methods
///
/// ## `build`
///
/// Constructs a new [`ErrorResponse`] instance from an error and an optional detail message.
///
/// ### Arguments
///
/// * `error` - A reference to a value implementing [`ToString`], representing the error message.
/// * `detail` - An optional reference to a value implementing [`ToString`],
///   providing additional error details.
///
/// ### Returns
///
/// A new [`ErrorResponse`] instance containing an [`ErrorRepository`] with the provided error information.
///
/// ### Type Parameters
///
/// * `T` - The type of the error and detail parameters, must implement [`ToString`].
use function_name::named;
use Entities::{
    Interfaces::IDataRepository::IDataRepository,
    Repositories::ErrorRepository::ErrorRepository,
};
use UseCases::Interfaces::IResponse::IResponse;

#[repr(C)]
pub struct ErrorResponse {
    pub repository: Box<dyn IDataRepository>,
}

impl IResponse for ErrorResponse {
    fn hasRepository(&self) -> bool {
        true
    }

    fn getRepository(&self) -> &dyn IDataRepository {
        self.repository.as_ref()
    }
}

impl ErrorResponse {
    #[named]
    pub fn build<T>(error: &T, detail: Option<&T>) -> Self where T: ToString {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&format!("ErrorResponse::{}", function_name!())]
        );

        let error = error.to_string();
        let detail = detail.map(ToString::to_string);
        Self {
            repository: Box::new(ErrorRepository::new(&error, detail.as_ref())),
        }
    }
}
