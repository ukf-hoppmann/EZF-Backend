/// Represents the response for a database load operation, containing an optional repository.
///
/// # Fields
/// - `repository`: An optional boxed trait object implementing `IDataRepository`.
///
/// # Features
/// - Conditional compilation is used to support cache and non-cache modes.
///
/// # Main Responsibilities
/// - Provides access to the loaded repository via the `IResponse` trait.
/// - Handles repository creation and error handling for various user functions and repository types.
/// - Supports transactional operations for repository initialization and data loading.
///
/// # Key Methods
/// - `build`: Constructs a `LoadResponse` based on the request and repository type, optionally using a cache.
/// - `build_config_user_group_repo`: Initializes a `ConfigUserGroupRepository` in a transaction.
/// - `build_core_data_repo`: Initializes a `CoreDataRepository` in a transaction, with or without cache support.
/// - `build_result_repo`: Initializes a `ResultDataRepository` in a transaction.
///
/// # Helper Functions
/// - `make_error_repo`: Creates an error repository and logs the error.
/// - `make_simple_error_repo`: Creates a simple error repository without logging.
/// - `parse_user_query`: Parses a user query string into username and queries.
/// - Various async functions for loading specific data (e.g., forms, fields, datasets).
///
/// # Macros
/// - `run_repo_transaction!`: Macro to execute repository operations within a transaction, handling commit/rollback and error mapping.
///
/// # Usage
/// This struct is used internally to encapsulate the result of a database load operation, providing a unified interface for accessing repositories and handling errors.
#[cfg(feature = "support_cache")]
use crate::{
    Filtering::CachedFilterManager::cache_factory::SingletonReader,
    Filtering::CachedFilterManager::raw_cache_factory::SingletonRawReader,
};
#[cfg(feature = "support_cache")]
use std::sync::OnceLock;
use function_name::named;
use welds::{ connections::mssql::MssqlClient, Client, TransactStart, WeldsError };
use Common::Database::MsSql::Config::MsSqlConfig::Config;
use Entities::{
    Data::Result::ResultData,
    Interfaces::{ IDataRepository::IDataRepository, KindOfRepoType, KindOfUserFunction },
    Repositories::{
        CoreDataRepository::CoreDataRepository,
        ErrorRepository::ErrorRepository,
        ResultDataRepository::ResultDataRepository,
    },
};
use uuid::Uuid;
use UseCases::{
    Interfaces::{ IRequest::IRequest, IResponse::IResponse },
    Requests::LoadDatabaseRequest::LoadDatabaseRequest,
};
use crate::DataAccess::ProcessReader::ProcessReader::read_process_table;
use crate::{ Transformation::Query::Genetics::SnvLoader::read_snv_payload, logErrorMessage };

#[repr(C)]
#[derive(Default)]
pub(crate) struct LoadResponse {
    pub(crate) repository: Option<Box<dyn IDataRepository>>,
}

impl IResponse for LoadResponse {
    fn hasRepository(&self) -> bool {
        self.repository.is_some()
    }

    fn getRepository(&self) -> &dyn IDataRepository {
        self.repository.as_deref().expect("LoadResponse does not contain a repository")
    }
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

fn parse_user_query(queries: &[String]) -> Result<(String, Vec<String>), WeldsError> {
    let first = queries
        .first()
        .ok_or_else(|| WeldsError::MigrationError("Missing query".to_string()))?;

    let (username, query) = first
        .split_once(';')
        .ok_or_else(||
            WeldsError::MigrationError("Expected query format 'username;query'".to_string())
        )?;

    Ok((username.to_string(), vec![query.to_string()]))
}

async fn load_form_list_by_process_id(
    request: &LoadDatabaseRequest,
    repository: &mut Box<CoreDataRepository>,
    transaction: &dyn Client
) -> Result<(), WeldsError> {
    let processes = read_process_table(transaction).await?;
    crate::Transformation::Query::FormListByProcessId::CreateFormlistByProcessId(
        &processes,
        &request.queries,
        repository,
        transaction
    ).await?;
    Ok(())
}

async fn load_form_fields_by_form_id(
    request: &LoadDatabaseRequest,
    repository: &mut Box<CoreDataRepository>,
    transaction: &dyn Client
) -> Result<(), WeldsError> {
    let processes = read_process_table(transaction).await?;
    let (username, queries) = parse_user_query(&request.queries)?;
    crate::Transformation::Query::FormFieldsByFormId::CreateFormFieldsByFormId(
        &username,
        &processes,
        &queries,
        repository,
        transaction
    ).await?;
    Ok(())
}

async fn load_recursive_form_fields_by_form_id(
    request: &LoadDatabaseRequest,
    repository: &mut Box<CoreDataRepository>,
    transaction: &dyn Client
) -> Result<(), WeldsError> {
    let processes = read_process_table(transaction).await?;
    let (username, queries) = parse_user_query(&request.queries)?;

    crate::Transformation::Query::RecursiveFormFieldsByFormId::create_recursive_form_fields_by_form_id(
        &username,
        &processes,
        &queries,
        repository,
        transaction
    ).await?;
    Ok(())
}

async fn load_field_extensions(
    request: &LoadDatabaseRequest,
    repository: &mut Box<CoreDataRepository>,
    transaction: &dyn Client
) -> Result<(), WeldsError> {
    let (_, queries) = parse_user_query(&request.queries)?;

    crate::Transformation::Query::FieldExtensionByIds::create_field_extensions(
        &queries,
        repository,
        transaction
    ).await?;
    Ok(())
}

async fn export_dataset(
    request: &LoadDatabaseRequest,
    repository: &mut Box<ResultDataRepository>,
    transaction: &dyn Client
) -> Result<(), WeldsError> {
    let (username, queries) = parse_user_query(&request.queries)?;

    crate::Transformation::Query::DBExport::DatasetExporter::dataset_export(
        &username,
        &queries,
        repository,
        transaction
    ).await?;
    Ok(())
}

async fn load_snv_data(
    request: &LoadDatabaseRequest,
    repository: &mut ResultDataRepository,
    transaction: &dyn Client
) -> Result<(), WeldsError> {
    let encoded_patient_ids = request.queries
        .first()
        .ok_or_else(|| WeldsError::MigrationError("Missing SNV patient IDs".to_string()))?;

    let patient_ids: Vec<Uuid> = serde_json
        ::from_str(encoded_patient_ids)
        .map_err(|error| WeldsError::MigrationError(error.to_string()))?;

    let sql_expression = crate::DataAccess::SqlAssets::get_query_expression(
        Infrastructure::Datasource::QueryType::QuerySnvLoadedResultData
    )?;

    let result = read_snv_payload(&sql_expression, &patient_ids, transaction).await?;

    let encoded_result = serde_json
        ::to_string(&result)
        .map_err(|error| WeldsError::MigrationError(error.to_string()))?;
    repository.result = Some(Box::new(ResultData::new(&encoded_result)));

    Ok(())
}

impl LoadResponse {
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
            &[&("LoadResponse::".to_string() + function_name!())]
        );

        let repository = match request_ref.as_ref().convert().downcast_ref::<LoadDatabaseRequest>() {
            Some(request) =>
                match request.repository {
                    KindOfRepoType::COREDATAREPO => {
                        #[cfg(feature = "support_cache")]
                        {
                            Self::build_core_data_repo(
                                function_name!(),
                                instance2,
                                connector,
                                request
                            )
                        }
                        #[cfg(feature = "no_cache_support")]
                        {
                            Self::build_core_data_repo(function_name!(), connector, request)
                        }
                    }
                    KindOfRepoType::RESULTREPO => {
                        #[cfg(feature = "support_cache")]
                        {
                            Self::build_result_repo(function_name!(), instance1, connector, request)
                        }
                        #[cfg(feature = "no_cache_support")]
                        {
                            Self::build_result_repo(function_name!(), connector, request)
                        }
                    }
                    _ => Some(make_simple_error_repo("Repository type not implemented")),
                }
            None => Some(make_simple_error_repo("Invalid request type for LoadResponse")),
        };

        LoadResponse { repository }
    }

    #[cfg(feature = "no_cache_support")]
    #[named]
    fn build_core_data_repo(
        _fn_name: &str,
        connector: &mut MssqlClient,
        request: &LoadDatabaseRequest
    ) -> Option<Box<dyn IDataRepository>> {
        match request.userFunction {
            KindOfUserFunction::PATIENTLIST =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    CoreDataRepository,
                    "Error while loading patient list",
                    |repository, transaction|
                        crate::Transformation::Query::Patientlist::CreatePatientlist(
                            &request.queries,
                            &mut repository,
                            &transaction
                        )
                ),

            KindOfUserFunction::PROCESSLISTTEMPLATES =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    CoreDataRepository,
                    "Error while loading process list templates",
                    |repository, transaction|
                        crate::Transformation::Query::ProcessListTemplate::CreateTemplateProcessList(
                            &request.queries,
                            &mut repository,
                            &transaction
                        )
                ),

            KindOfUserFunction::PROCESSLISTBYPATIENTID =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    CoreDataRepository,
                    "Error while loading process list by patient id",
                    |repository, transaction|
                        crate::Transformation::Query::ProcessListByPatientId::CreateProcessListByPatientId(
                            &request.queries,
                            &mut repository,
                            &transaction
                        )
                ),

            KindOfUserFunction::FORMLISTBYPROCESSID =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    CoreDataRepository,
                    "Error while loading form list by process id",
                    |repository, transaction|
                        load_form_list_by_process_id(request, &mut repository, &transaction)
                ),

            KindOfUserFunction::FORMFIELDSBYFORMID =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    CoreDataRepository,
                    "Error while loading form fields by form id",
                    |repository, transaction|
                        load_form_fields_by_form_id(request, &mut repository, &transaction)
                ),

            KindOfUserFunction::RECURSIVEFORMFIELDSBYFORMID =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    CoreDataRepository,
                    "Error while loading recursive form fields by form id",
                    |repository, transaction|
                        load_recursive_form_fields_by_form_id(
                            request,
                            &mut repository,
                            &transaction
                        )
                ),

            KindOfUserFunction::FIELDEXTENSION =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    CoreDataRepository,
                    "Error while loading field extension",
                    |repository, transaction|
                        load_field_extension(request, &mut repository, &transaction)
                ),

            KindOfUserFunction::VIEWBYPROCESSID =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    CoreDataRepository,
                    "Error while loading view by process id",
                    |repository, transaction|
                        crate::Transformation::Query::ViewProcessValuesByProcessId::GetViewProcessValuesByProcessId(
                            &request.queries,
                            &mut repository,
                            &transaction
                        )
                ),

            _ =>
                Some(
                    make_simple_error_repo("User function not implemented for CoreDataRepository")
                ),
        }
    }

    #[cfg(feature = "support_cache")]
    #[named]
    fn build_core_data_repo(
        _fn_name: &str,
        instance: &'static OnceLock<SingletonRawReader<crate::InternalData::Scheme::ProcessViewModels::ComplexPatientRow>>,
        connector: &mut MssqlClient,
        request: &LoadDatabaseRequest
    ) -> Option<Box<dyn IDataRepository>> {
        match request.userFunction {
            KindOfUserFunction::PATIENTLIST =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    CoreDataRepository,
                    "Error while loading patient list",
                    |repository, transaction|
                        crate::Transformation::Query::Patientlist::CreatePatientlist(
                            &request.queries,
                            &mut repository,
                            &transaction
                        )
                ),

            KindOfUserFunction::PROCESSLISTTEMPLATES =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    CoreDataRepository,
                    "Error while loading process list templates",
                    |repository, transaction|
                        crate::Transformation::Query::ProcessListTemplate::CreateTemplateProcessList(
                            &request.queries,
                            &mut repository,
                            &transaction
                        )
                ),

            KindOfUserFunction::PROCESSLISTBYPATIENTID =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    CoreDataRepository,
                    "Error while loading process list by patient id",
                    |repository, transaction|
                        crate::Transformation::Query::ProcessListByPatientId::CreateProcessListByPatientId(
                            &request.queries,
                            &mut repository,
                            &transaction
                        )
                ),

            KindOfUserFunction::FORMLISTBYPROCESSID =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    CoreDataRepository,
                    "Error while loading form list by process id",
                    |repository, transaction|
                        load_form_list_by_process_id(request, &mut repository, &transaction)
                ),

            KindOfUserFunction::FORMFIELDSBYFORMID =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    CoreDataRepository,
                    "Error while loading form fields by form id",
                    |repository, transaction|
                        load_form_fields_by_form_id(request, &mut repository, &transaction)
                ),

            KindOfUserFunction::RECURSIVEFORMFIELDSBYFORMID =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    CoreDataRepository,
                    "Error while loading recursive form fields by form id",
                    |repository, transaction|
                        load_recursive_form_fields_by_form_id(
                            request,
                            &mut repository,
                            &transaction
                        )
                ),

            KindOfUserFunction::FIELDEXTENSION =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    CoreDataRepository,
                    "Error while loading field extension",
                    |repository, transaction|
                        load_field_extensions(request, &mut repository, &transaction)
                ),

            KindOfUserFunction::VIEWBYPROCESSID =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    CoreDataRepository,
                    "Error while loading view by process id",
                    |repository, transaction|
                        crate::Transformation::Query::ViewProcessValuesByProcessId::GetViewProcessValuesByProcessId(
                            instance,
                            &request.queries,
                            &mut repository,
                            &transaction
                        )
                ),

            _ =>
                Some(
                    make_simple_error_repo("User function not implemented for CoreDataRepository")
                ),
        }
    }

    #[cfg(feature = "no_cache_support")]
    #[named]
    fn build_result_repo(
        _fn_name: &str,
        connector: &mut MssqlClient,
        request: &LoadDatabaseRequest
    ) -> Option<Box<dyn IDataRepository>> {
        match request.userFunction {
            KindOfUserFunction::SNVLOAD =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    ResultDataRepository,
                    "Error while loading SNV raw data",
                    |repository, transaction| load_snv_data(request, &mut repository, &transaction)
                ),

            KindOfUserFunction::DATASETEXPORTER =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    ResultDataRepository,
                    "Error while exporting dataset",
                    |repository, transaction| export_dataset(request, &mut repository, &transaction)
                ),

            KindOfUserFunction::TABLEROWCOUNT =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    ResultDataRepository,
                    "Error while loading patient list",
                    |repository, transaction|
                        crate::Transformation::Query::PatientRowCount::GetPatientRowCount(
                            &request.queries,
                            &mut repository,
                            &transaction
                        )
                ),

            KindOfUserFunction::VIEWBYPROCESSIDROWCOUNT =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    ResultDataRepository,
                    "Error while loading patient list",
                    |repository, transaction|
                        crate::Transformation::Query::ViewProcessValuesByProcessIdRowCount::GetViewProcessValuesByProcessIdRowCount(
                            &request.queries,
                            &mut repository,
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
        _fn_name: &str,
        instance: &'static OnceLock<SingletonReader<crate::InternalData::Scheme::AggregatedPatientCountResultData>>,
        connector: &mut MssqlClient,
        request: &LoadDatabaseRequest
    ) -> Option<Box<dyn IDataRepository>> {
        match request.userFunction {
            KindOfUserFunction::SNVLOAD =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    ResultDataRepository,
                    "Error while loading SNV raw data",
                    |repository, transaction| load_snv_data(request, &mut repository, &transaction)
                ),

            KindOfUserFunction::DATASETEXPORTER =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    ResultDataRepository,
                    "Error while exporting dataset",
                    |repository, transaction| export_dataset(request, &mut repository, &transaction)
                ),

            KindOfUserFunction::TABLEROWCOUNT =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    ResultDataRepository,
                    "Error while loading patient list",
                    |repository, transaction|
                        crate::Transformation::Query::PatientRowCount::GetPatientRowCount(
                            &request.queries,
                            &mut repository,
                            &transaction
                        )
                ),

            KindOfUserFunction::VIEWBYPROCESSIDROWCOUNT =>
                Common::run_reading_repo_transaction!(
                    function_name!(),
                    connector,
                    request,
                    ResultDataRepository,
                    "Error while loading patient list",
                    |repository, transaction|
                        crate::Transformation::Query::ViewProcessValuesByProcessIdRowCount::GetViewProcessValuesByProcessIdRowCount(
                            instance,
                            &request.queries,
                            &mut repository,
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
