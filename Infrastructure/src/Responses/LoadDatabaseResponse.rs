/// Response object produced by the *load database* use case.
///
/// This type wraps a concrete repository implementation behind
/// [`IDataRepository`] and indicates whether a valid repository was created.
///
/// # Behavior
/// - `has_repository == true`: a supported repository was constructed.
/// - `has_repository == false`: a fallback/error repository is stored instead.
///
/// The fallback repository allows callers to keep working with a repository
/// object even when request validation fails.
///
/// Implements [`IResponse`].
///
/// # Fields
/// - `repository`: boxed repository implementation used by downstream code.
/// - `has_repository`: flag indicating whether repository creation succeeded.

/// Returns whether this response contains a successfully created repository.
///
/// `true` means a supported repository was selected and initialized.
/// `false` means a fallback/error repository was injected.

/// Returns the repository as a trait object reference.
///
/// The returned repository is always present:
/// - either a concrete valid repository,
/// - or a fallback/error repository when initialization failed.

/// Builds a [`LoadDatabaseResponse`] from a generic request.
///
/// # Flow
/// 1. Logs invocation for diagnostics.
/// 2. Attempts to downcast the incoming request to [`LoadDatabaseRequest`].
/// 3. Selects repository based on `request.repository`:
///    - `COREDATAREPO` → `CoreDataRepository`
///    - `TESTREPO` with non-empty queries → `TestRepository`
///    - `TESTREPO` with empty queries → `ErrorRepository`
///    - unsupported type → fallback/error response
///
/// # Returns
/// - A response with `has_repository = true` when a valid repository is built.
/// - A response with `has_repository = false` and fallback repository otherwise.

/// Constructs a successful response containing the provided repository.
///
/// Sets `has_repository` to `true`.

/// Constructs a failure response with a fallback repository initialized
/// from the provided message.
///
/// Sets `has_repository` to `false`.
use function_name::named;
use Entities::{
    Interfaces::{ IDataRepository::IDataRepository, KindOfRepoType },
    Repositories::{
        CoreDataRepository::CoreDataRepository,
        ErrorRepository::ErrorRepository,
        TestRepository::TestRepository,
    },
};
use UseCases::{
    Interfaces::{ IRequest::IRequest, IResponse::IResponse },
    Requests::LoadDatabaseRequest::LoadDatabaseRequest,
};

#[repr(C)]
pub struct LoadDatabaseResponse {
    pub(crate) repository: Box<dyn IDataRepository>,
    has_repository: bool,
}

impl IResponse for LoadDatabaseResponse {
    fn hasRepository(&self) -> bool {
        self.has_repository
    }

    fn getRepository(&self) -> &dyn IDataRepository {
        self.repository.as_ref()
    }
}

impl LoadDatabaseResponse {
    #[named]
    pub(crate) fn build(request: Box<dyn IRequest>) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&format!("LoadDatabaseResponse::{}", function_name!())]
        );

        let Some(request) = request.convert().downcast_ref::<LoadDatabaseRequest>() else {
            return Self::without_repository("Invalid request type for LoadDatabaseResponse");
        };

        match request.repository {
            KindOfRepoType::COREDATAREPO =>
                Self::with_repository(Box::new(CoreDataRepository::default())),
            KindOfRepoType::TESTREPO if !request.queries.is_empty() => {
                Self::with_repository(Box::new(TestRepository::default()))
            }
            KindOfRepoType::TESTREPO =>
                Self::with_repository(
                    Box::new(ErrorRepository::new("Queries should not be empty", None))
                ),
            unsupported =>
                Self::without_repository(
                    &format!("Unsupported database repository type: {:?}", unsupported)
                ),
        }
    }

    fn with_repository(repository: Box<dyn IDataRepository>) -> Self {
        Self {
            repository,
            has_repository: true,
        }
    }

    fn without_repository(message: &str) -> Self {
        Self {
            repository: super::fallback_repository(message),
            has_repository: false,
        }
    }
}
