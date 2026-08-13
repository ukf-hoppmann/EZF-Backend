/// Builds a [`LoadFileResponse`] from a polymorphic request by loading and
/// materializing a concrete repository implementation.
///
/// # Overview
/// This response type wraps a boxed [`IDataRepository`] and exposes whether a
/// valid repository could be created from the incoming request.
///
/// The [`build`] function:
/// - Logs invocation for diagnostics.
/// - Attempts to downcast the generic [`IRequest`] to [`LoadFileRequest`].
/// - Creates a repository based on `request.repository`:
///   - `COREDATAREPO` → loads `PatientCore` entries from JSON files.
///   - `CONFIGREPO` → loads `MainConfig` entries from JSON files and wraps them
///     into `ConfigCore`.
///   - `TESTREPO` → returns a default `TestRepository`.
///   - Any other variant → returns a fallback repository and marks the response
///     as not containing a valid repository.
///
/// # Error Handling
/// - Invalid request type produces a fallback repository.
/// - File read failures are skipped per file.
/// - JSON parse failures are skipped per file.
/// - Unsupported repository type produces a fallback repository.
///
/// # Invariants
/// - `has_repository == true` implies a repository was successfully selected and
///   created for the requested type.
/// - `has_repository == false` implies a fallback repository is returned.
///
/// # Helper Functions
/// - `with_repository`: wraps a valid repository and sets `has_repository = true`.
/// - `without_repository`: wraps a fallback repository and sets
///   `has_repository = false`.
/// - `load_core_data_repository`: reads JSON files into `PatientCore` objects and
///   appends them to `CoreDataRepository::molgenDbData`.
/// - `load_config_repository`: reads JSON files into `MainConfig`, wraps each
///   value into `ConfigCore`, and inserts by `get_type()` into
///   `ConfigRepository::settingsMap`.
///
/// # Notes
/// - Loading is best-effort: malformed or unreadable files do not abort the
///   process.
/// - The returned repository is always present as a trait object, even when
///   fallback behavior is used.
use function_name::named;
use Common::Helper::Functions::readfiletostring;
use Entities::{
    Data::{ ConfigCore::{ ConfigCore, MainConfig }, PatientCore::PatientCore },
    Interfaces::{ IData::IData, IDataRepository::IDataRepository, KindOfRepoType },
    Repositories::{
        ConfigRepository::ConfigRepository,
        CoreDataRepository::CoreDataRepository,
        TestRepository::TestRepository,
    },
};
use UseCases::{
    Interfaces::{ IRequest::IRequest, IResponse::IResponse },
    Requests::LoadFileRequest::LoadFileRequest,
};

#[repr(C)]
pub struct LoadFileResponse {
    pub(crate) repository: Box<dyn IDataRepository>,
    has_repository: bool,
}

impl IResponse for LoadFileResponse {
    fn hasRepository(&self) -> bool {
        self.has_repository
    }

    fn getRepository(&self) -> &dyn IDataRepository {
        self.repository.as_ref()
    }
}

impl LoadFileResponse {
    #[named]
    pub(crate) fn build(request: Box<dyn IRequest>) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&format!("LoadFileResponse::{}", function_name!())]
        );

        let Some(request) = request.convert().downcast_ref::<LoadFileRequest>() else {
            return Self::without_repository("Invalid request type for LoadFileResponse");
        };

        match request.repository {
            KindOfRepoType::COREDATAREPO =>
                Self::with_repository(load_core_data_repository(&request.files)),
            KindOfRepoType::CONFIGREPO =>
                Self::with_repository(load_config_repository(&request.files)),
            KindOfRepoType::TESTREPO => Self::with_repository(Box::new(TestRepository::default())),
            unsupported =>
                Self::without_repository(
                    &format!("Unsupported file repository type: {:?}", unsupported)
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

fn load_core_data_repository(files: &[String]) -> Box<dyn IDataRepository> {
    let mut repository = CoreDataRepository::default();

    for filename in files {
        let Ok(jsoninput) = readfiletostring(filename) else {
            continue;
        };

        if let Ok(patientcore) = serde_json::from_str::<PatientCore>(&jsoninput) {
            repository.molgenDbData.push(Box::new(patientcore));
        }
    }

    Box::new(repository)
}

fn load_config_repository(files: &[String]) -> Box<dyn IDataRepository> {
    let mut repository = ConfigRepository::default();

    for filename in files {
        let Ok(jsoninput) = readfiletostring(filename) else {
            continue;
        };

        if let Ok(config) = serde_json::from_str::<MainConfig>(&jsoninput) {
            let config_core = ConfigCore {
                mainConfig: config,
                ..ConfigCore::default()
            };
            repository.settingsMap.insert(config_core.get_type(), Box::new(config_core));
        }
    }

    Box::new(repository)
}
