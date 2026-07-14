/// Represents the response structure for a file save operation.
///
/// This struct implements the [`IResponse`] trait and is used to encapsulate
/// the result of a file save request. It holds an optional data repository
/// and a flag indicating whether a valid repository is present.
///
/// # Fields
///
/// * `repository` - A boxed dynamic reference to an [`IDataRepository`] implementation.
///   If no valid repository is available, a fallback repository is used.
/// * `has_repository` - A boolean flag indicating whether a valid repository
///   has been assigned to this response.
///
/// # Examples
///
/// ```rust
/// let response = SaveFileResponse::build(request);
/// if response.hasRepository() {
///     let repo = response.getRepository();
///     // Use repository...
/// }
/// ```
///
/// # Notes
///
/// * This struct uses `#[repr(C)]` for C-compatible memory layout.
/// * When built via [`SaveFileResponse::build`], the response will always
///   default to a fallback repository with `has_repository` set to `false`,
///   as `SaveFileResponse` does not contain an actual repository.
use function_name::named;
use Entities::Interfaces::IDataRepository::IDataRepository;
use UseCases::Interfaces::{ IRequest::IRequest, IResponse::IResponse };

#[repr(C)]
pub struct SaveFileResponse {
    pub(crate) repository: Box<dyn IDataRepository>,
    has_repository: bool,
}

impl IResponse for SaveFileResponse {
    fn hasRepository(&self) -> bool {
        self.has_repository
    }

    fn getRepository(&self) -> &dyn IDataRepository {
        self.repository.as_ref()
    }
}

impl SaveFileResponse {
    #[named]
    pub(crate) fn build(_request: Box<dyn IRequest>) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&format!("SaveFileResponse::{}", function_name!())]
        );

        Self {
            repository: super::fallback_repository(
                "SaveFileResponse does not contain a repository"
            ),
            has_repository: false,
        }
    }
}
