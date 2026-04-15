/// The `SaveResponse` struct and its associated implementation provide a unified response type for
/// save operations in the MolgenDB plugin. It encapsulates the result of a database save operation,
/// which may be a repository containing persisted data, result data, or error information.
///
/// # Features
/// - Supports both cache-enabled and cache-disabled builds via conditional compilation.
/// - Handles different user functions and repository types, delegating to the appropriate
///   transaction logic and transformation modules.
/// - Provides error handling and logging for failed operations, including transaction management.
///
/// # Key Components
/// - `SaveResponse`: Holds an optional boxed `IDataRepository` trait object, representing the result
///   of a save operation.
/// - `build`: Main entry point for constructing a `SaveResponse` based on the incoming request,
///   repository type, and user function.
/// - Transaction Macros: `run_persist_transaction!` and `run_result_transaction!` encapsulate
///   transaction logic for persist and result operations, handling commit/rollback and error
///   reporting.
/// - Helper Functions: For error repository construction and user query parsing.
///
/// # Usage
/// The `SaveResponse::build` function is called with the necessary context (cache instance,
/// database connector, configuration, and request) to execute the appropriate save logic and
/// return a response containing the result or error.
///
/// # Conditional Compilation
/// - When the `support_cache` feature is enabled, cache invalidation and notification logic is
///   included.
/// - When the `no_cache_support` feature is enabled, cache-related code is omitted.
///
/// # Error Handling
/// - Errors during transaction start, commit, or the save operation itself are captured and
///   returned as error repositories, with detailed logging.
///
/// # Extensibility
/// - New user functions and repository types can be added by extending the match arms in
///   `build_persist_repo` and `build_result_repo`.
///
/// # Safety
/// - The code expects that the request types and user functions are validated upstream; otherwise,
///   error repositories are returned.
///
/// # Example
/// ```ignore
/// let response = SaveResponse::build(
///     #[cfg(feature = "support_cache")]
///     INSTANCE,
///     &mut connector,
///     &config,
///     request
/// );
/// if response.hasRepository() {
///     let repo = response.getRepository();
///     // Handle repository result...
/// }
/// ```
use crate::logErrorMessage;
#[cfg(feature = "support_cache")]
use crate::{
    Filtering::CachedFilterManager::cache_factory::{ SingletonReader },
    Filtering::CachedFilterManager::raw_cache_factory::{ SingletonRawReader },
};
use function_name::named;
#[cfg(feature = "support_cache")]
use std::sync::OnceLock;
use uuid::Uuid;
use welds::{ connections::mssql::MssqlClient, TransactStart, WeldsError };
use Common::Database::MsSql::Config::MsSqlConfig::Config;
use Entities::{
    Data::{ PersistCore::PersistData, Result::ResultData },
    Interfaces::{ IDataRepository::IDataRepository, KindOfRepoType, KindOfUserFunction },
    Repositories::{
        ErrorRepository::ErrorRepository,
        PersistDataRepository::PersistDataRepository,
        ResultDataRepository::ResultDataRepository,
    },
};
use UseCases::{
    Interfaces::{ IRequest::IRequest, IResponse::IResponse },
    Requests::SaveDatabaseRequest::SaveDatabaseRequest,
};

#[repr(C)]
#[derive(Default)]
pub(crate) struct SaveResponse {
    pub(crate) repository: Option<Box<dyn IDataRepository>>,
}

impl IResponse for SaveResponse {
    fn hasRepository(&self) -> bool {
        self.repository.is_some()
    }

    fn getRepository(&self) -> &dyn IDataRepository {
        self.repository.as_deref().expect("SaveResponse does not contain a repository")
    }
}

fn parse_user_query(queries: &[String]) -> Result<(String, Vec<String>), WeldsError> {
    let first = queries
        .first()
        .ok_or_else(|| WeldsError::MigrationError("Missing query".to_string()))?;

    let (username, query) = first
        .split_once(';')
        .ok_or_else(|| {
            WeldsError::MigrationError("Expected query format 'username;query'".to_string())
        })?;

    Ok((username.to_string(), vec![query.to_string()]))
}

fn make_error_repo(
    fn_name: &str,
    user_function: &KindOfUserFunction,
    message: &'static str,
    err: impl std::fmt::Display
) -> Box<dyn IDataRepository> {
    let repo = Box::new(ErrorRepository::new(message, Some(&err.to_string())));
    logErrorMessage(fn_name, user_function, &repo);
    repo
}

fn make_simple_error_repo(message: &'static str) -> Box<dyn IDataRepository> {
    Box::new(ErrorRepository::new(message, None))
}

fn build_persist_error_repo(
    fn_name: &str,
    user_function: &KindOfUserFunction,
    user_message: &'static str,
    err: impl std::fmt::Display,
    repository: &mut PersistDataRepository
) {
    let persist = Box::new(PersistData {
        data: None,
        error: Some(Entities::Data::Error::ErrorData {
            userMessage: user_message.to_string(),
            detailedMessage: Some(err.to_string()),
        }),
    });

    let mut error_repo = Box::new(ErrorRepository::default());
    error_repo.error = Some(
        Box::new(persist.error.as_ref().expect("PersistData error should exist").clone())
    );

    logErrorMessage(fn_name, user_function, &error_repo);
    repository.persistence = Some(persist);
}

impl SaveResponse {
    #[named]
    pub(crate) fn build(
        #[cfg(
            feature = "support_cache"
        )] instance1: &'static OnceLock<SingletonReader<crate::InternalData::Scheme::AggregatedPatientCountResultData>>,
        #[cfg(
            feature = "support_cache"
        )] instance2: &'static OnceLock<SingletonRawReader<crate::InternalData::Scheme::ProcessViewModels::ComplexPatientRow>>,
        connector: &mut MssqlClient,
        _config: &Config,
        request_ref: Box<dyn IRequest>
    ) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("SaveResponse::".to_string() + function_name!())]
        );

        let repository = match request_ref.as_ref().convert().downcast_ref::<SaveDatabaseRequest>() {
            Some(request) =>
                match parse_user_query(&request.queries) {
                    Ok((username, queries)) =>
                        match request.repository {
                            KindOfRepoType::PERSISTREPO => {
                                #[cfg(feature = "support_cache")]
                                {
                                    Self::build_persist_repo(
                                        instance1,
                                        instance2,
                                        connector,
                                        request,
                                        &username,
                                        &queries
                                    )
                                }
                                #[cfg(feature = "no_cache_support")]
                                {
                                    Self::build_persist_repo(
                                        connector,
                                        request,
                                        &username,
                                        &queries
                                    )
                                }
                            }
                            KindOfRepoType::RESULTREPO => {
                                #[cfg(feature = "support_cache")]
                                {
                                    Self::build_result_repo(
                                        instance1,
                                        instance2,
                                        connector,
                                        request,
                                        &username,
                                        &queries
                                    )
                                }
                                #[cfg(feature = "no_cache_support")]
                                {
                                    Self::build_result_repo(connector, request, &username, &queries)
                                }
                            }
                            _ => Some(make_simple_error_repo("Repository type not implemented")),
                        }
                    Err(err) =>
                        Some(
                            make_error_repo(
                                function_name!(),
                                &request.userFunction,
                                "Invalid save query payload",
                                err
                            )
                        ),
                }
            None => Some(make_simple_error_repo("Invalid request type for SaveResponse")),
        };

        SaveResponse { repository }
    }

    #[cfg(feature = "no_cache_support")]
    #[named]
    fn build_persist_repo(
        connector: &mut MssqlClient,
        request: &SaveDatabaseRequest,
        username: &str,
        queries: &[String]
    ) -> Option<Box<dyn IDataRepository>> {
        match request.userFunction {
            KindOfUserFunction::FORMBYPATIENTID =>
                Common::run_persist_repo_transaction!(
                    cache1 = none,
                    cache2 = none,
                    function_name!(),
                    connector,
                    request,
                    username,
                    "Error while persisting form data.",
                    |repository, transaction|
                        crate::Transformation::Write::FormUpdater::InsertOrUpdateForm(
                            username,
                            &queries.to_vec(),
                            &mut repository,
                            &transaction
                        )
                ),

            KindOfUserFunction::RECURSIVEFORMBYPATIENTID =>
                Common::run_persist_repo_transaction!(
                    cache1 = none,
                    cache2 = none,
                    function_name!(),
                    connector,
                    request,
                    username,
                    "Error while persisting recursive form data.",
                    |repository, transaction|
                        crate::Transformation::Write::RecursiveFormUpdater::InsertOrUpdateRecursiveForm(
                            username,
                            &queries.to_vec(),
                            &mut repository,
                            &transaction
                        )
                ),

            KindOfUserFunction::SINGLEPATIENT =>
                Common::run_persist_repo_transaction!(
                    cache1 = none,
                    cache2 = none,
                    function_name!(),
                    connector,
                    request,
                    username,
                    "Error while persisting patient data.",
                    |repository, transaction|
                        crate::Transformation::Write::PatientUpdater::InsertOrUpdatePatient(
                            username,
                            &queries.to_vec(),
                            &mut repository,
                            &transaction
                        )
                ),

            KindOfUserFunction::PERSISTALLPATIENTSFORANALYSIS => {
                let error_repo = Box::new(
                    ErrorRepository::new("Analyse database feature has not been activated", None)
                );
                logErrorMessage(function_name!(), &request.userFunction, &error_repo);
                Some(error_repo)
            }

            _ =>
                Some(
                    make_simple_error_repo(
                        "User function not implemented for PersistDataRepository"
                    )
                ),
        }
    }

    #[cfg(feature = "support_cache")]
    #[named]
    fn build_persist_repo(
        instance1: &'static OnceLock<SingletonReader<crate::InternalData::Scheme::AggregatedPatientCountResultData>>,
        instance2: &'static OnceLock<SingletonRawReader<crate::InternalData::Scheme::ProcessViewModels::ComplexPatientRow>>,
        connector: &mut MssqlClient,
        request: &SaveDatabaseRequest,
        username: &str,
        queries: &[String]
    ) -> Option<Box<dyn IDataRepository>> {
        match request.userFunction {
            KindOfUserFunction::FORMBYPATIENTID =>
                Common::run_persist_repo_transaction!(
                    cache1 = instance1,
                    cache2 = instance2,
                    function_name!(),
                    connector,
                    request,
                    username,
                    "Error while persisting form data.",
                    |repository, transaction|
                        crate::Transformation::Write::FormUpdater::InsertOrUpdateForm(
                            username,
                            &queries.to_vec(),
                            &mut repository,
                            &transaction
                        )
                ),

            KindOfUserFunction::RECURSIVEFORMBYPATIENTID =>
                Common::run_persist_repo_transaction!(
                    cache1 = instance1,
                    cache2 = instance2,
                    function_name!(),
                    connector,
                    request,
                    username,
                    "Error while persisting recursive form data.",
                    |repository, transaction|
                        crate::Transformation::Write::RecursiveFormUpdater::InsertOrUpdateRecursiveForm(
                            username,
                            &queries.to_vec(),
                            &mut repository,
                            &transaction
                        )
                ),

            KindOfUserFunction::SINGLEPATIENT =>
                Common::run_persist_repo_transaction!(
                    cache1 = instance1,
                    cache2 = instance2,
                    function_name!(),
                    connector,
                    request,
                    username,
                    "Error while persisting patient data.",
                    |repository, transaction|
                        crate::Transformation::Write::PatientUpdater::InsertOrUpdatePatient(
                            username,
                            &queries.to_vec(),
                            &mut repository,
                            &transaction
                        )
                ),

            KindOfUserFunction::PERSISTALLPATIENTSFORANALYSIS => {
                let error_repo = Box::new(
                    ErrorRepository::new("Analyse database feature has not been activated", None)
                );
                logErrorMessage(function_name!(), &request.userFunction, &error_repo);
                Some(error_repo)
            }

            _ =>
                Some(
                    make_simple_error_repo(
                        "User function not implemented for PersistDataRepository"
                    )
                ),
        }
    }

    #[cfg(feature = "no_cache_support")]
    #[named]
    fn build_result_repo(
        connector: &mut MssqlClient,
        request: &SaveDatabaseRequest,
        username: &str,
        queries: &[String]
    ) -> Option<Box<dyn IDataRepository>> {
        match request.userFunction {
            KindOfUserFunction::DATASETIMPORTER =>
                Common::run_result_repo_transaction!(
                    cache1 = none,
                    cache2 = none,
                    function_name!(),
                    connector,
                    request,
                    username,
                    "{} rows affected.",
                    "Error while importing patient and process datasets",
                    |transaction|
                        crate::Transformation::Write::DBImport::DatasetImporter::DatasetImport(
                            username,
                            &queries.to_vec(),
                            &transaction
                        )
                ),

            KindOfUserFunction::PROCSSTEMPLATEIMPORTER =>
                Common::run_result_repo_transaction!(
                    cache1 = none,
                    cache2 = none,
                    function_name!(),
                    connector,
                    request,
                    username,
                    "{} rows affected.",
                    "Error while persisting process templates",
                    |transaction|
                        crate::Transformation::Write::DBImport::ProcessTemplatesLoader::LoadProcessTemplates(
                            username,
                            &queries.to_vec(),
                            &transaction
                        )
                ),

            KindOfUserFunction::SINGLEUSER =>
                Common::run_result_repo_transaction!(
                    cache1 = none,
                    cache2 = none,
                    function_name!(),
                    connector,
                    request,
                    username,
                    "{} rows affected.",
                    "Error while persisting user",
                    |transaction|
                        crate::Transformation::Write::UserUpdater::InsertOrUpdateUser(
                            username,
                            &queries.to_vec(),
                            &transaction
                        )
                ),

            _ =>
                Some(
                    make_simple_error_repo("User function not implemented for ResultDataRepository")
                ),
        }
    }

    #[cfg(feature = "support_cache")]
    #[named]
    fn build_result_repo(
        instance1: &'static OnceLock<SingletonReader<crate::InternalData::Scheme::AggregatedPatientCountResultData>>,
        instance2: &'static OnceLock<SingletonRawReader<crate::InternalData::Scheme::ProcessViewModels::ComplexPatientRow>>,
        connector: &mut MssqlClient,
        request: &SaveDatabaseRequest,
        username: &str,
        queries: &[String]
    ) -> Option<Box<dyn IDataRepository>> {
        match request.userFunction {
            KindOfUserFunction::DATASETIMPORTER =>
                Common::run_result_repo_transaction!(
                    cache1 = instance1,
                    cache2 = instance2,
                    function_name!(),
                    connector,
                    request,
                    username,
                    "{} rows affected.",
                    "Error while importing patient and process datasets",
                    |transaction|
                        crate::Transformation::Write::DBImport::DatasetImporter::DatasetImport(
                            username,
                            &queries.to_vec(),
                            &transaction
                        )
                ),

            KindOfUserFunction::PROCSSTEMPLATEIMPORTER =>
                Common::run_result_repo_transaction!(
                    cache1 = instance1,
                    cache2 = instance2,
                    function_name!(),
                    connector,
                    request,
                    username,
                    "{} rows affected.",
                    "Error while persisting process templates",
                    |transaction|
                        crate::Transformation::Write::DBImport::ProcessTemplatesLoader::LoadProcessTemplates(
                            username,
                            &queries.to_vec(),
                            &transaction
                        )
                ),

            KindOfUserFunction::SINGLEUSER =>
                Common::run_result_repo_transaction!(
                    cache1 = instance1,
                    cache2 = instance2,
                    function_name!(),
                    connector,
                    request,
                    username,
                    "{} rows affected.",
                    "Error while persisting user",
                    |transaction|
                        crate::Transformation::Write::UserUpdater::InsertOrUpdateUser(
                            username,
                            &queries.to_vec(),
                            &transaction
                        )
                ),

            _ =>
                Some(
                    make_simple_error_repo("User function not implemented for ResultDataRepository")
                ),
        }
    }
}
