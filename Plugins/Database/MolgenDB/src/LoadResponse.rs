/// Represents the response for a database load operation, encapsulating a repository instance.
///
/// # Fields
/// - `repository`: An optional boxed trait object implementing `IDataRepository`, representing the loaded repository.
///
/// # Implemented Traits
/// - `Default`: Provides a default value for `LoadResponse`.
/// - `IResponse`: Allows checking for and retrieving the contained repository.
///
/// # Methods
/// - `build`: Constructs a `LoadResponse` by executing the appropriate database queries and transformations
///   based on the provided request. Handles different repository types and user functions, performing
///   transactional operations and error handling. Depending on the feature flags, may use caching mechanisms.
///   Returns a `LoadResponse` containing the resulting repository or an error repository if an error occurs.
///
/// # Feature Flags
/// - `support_cache`: Enables cache-related functionality and parameters.
/// - `no_cache_support`: Disables cache-related functionality.
///
/// # Usage
/// Typically used as the response type for database load requests, providing access to the resulting repository
/// or error information if the operation failed.
#[cfg(feature = "no_cache_support")]
use crate::{ logErrorMessage, DataAccess::ProcessReader::ProcessReader::readProcessTable };
#[cfg(feature = "support_cache")]
use crate::{
    logErrorMessage,
    DataAccess::ProcessReader::ProcessReader::readProcessTable,
    Filtering::CachedFilterManager::ViewCacheFactory::SingletonReader,
};
use function_name::named;
#[cfg(feature = "support_cache")]
use std::sync::OnceLock;
use welds::{ connections::mssql::MssqlClient, TransactStart };
use Common::Database::MsSql::Config::MsSqlConfig::Config;
use Entities::{
    Interfaces::{ IDataRepository::IDataRepository, KindOfRepoType, KindOfUserFunction },
    Repositories::{
        ConfigUserGroupRepository::ConfigUserGroupRepository,
        CoreDataRepository::CoreDataRepository,
        ErrorRepository::ErrorRepository,
        ResultDataRepository::ResultDataRepository,
    },
};
use UseCases::{
    Interfaces::{ IRequest::IRequest, IResponse::IResponse },
    Requests::LoadDatabaseRequest::LoadDatabaseRequest,
};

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
        let response = self.repository.as_ref().unwrap();
        response.as_ref()
    }
}

impl LoadResponse {
    #[named]
    pub(crate) fn build(
        #[cfg(
            feature = "support_cache"
        )] INSTANCE: &'static OnceLock<SingletonReader<crate::InternalData::Scheme::AggregatedPatientsResultData>>,
        connector: &mut MssqlClient,
        _config: &Config,
        requestRef: Box<dyn IRequest>
    ) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("LoadResponse::".to_string() + function_name!())]
        );

        let mut this = LoadResponse::default();
        let requestOption = requestRef.as_ref().convert().downcast_ref::<LoadDatabaseRequest>();
        if let Some(request) = requestOption {
            match request.repository {
                KindOfRepoType::CONFIGUSERGROUPREPO => {
                    let transActionResult;
                    let mut repository = Box::new(ConfigUserGroupRepository::default());
                    match request.userFunction {
                        KindOfUserFunction::CONFIGURATION => {
                            transActionResult = async_std::task::block_on(async {
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    let result =
                                        crate::Transformation::Query::UserGroups::InitUserGroupsConfiguration(
                                            &request.queries,
                                            &mut repository,
                                            &transaction
                                        ).await;
                                    if result.is_ok() {
                                        let _ = transaction.commit().await;
                                        this.repository = Some(repository);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorRepo = Box::new(
                                            ErrorRepository::new(
                                                "Error while initialize user groups from database",
                                                Some(result.err().unwrap().to_string()).as_ref()
                                            )
                                        );
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo
                                        );

                                        this.repository = Some(errorRepo);
                                    }
                                }
                                this.repository
                            });
                            this.repository = transActionResult;
                        }
                        _ => unimplemented!(),
                    }
                }
                KindOfRepoType::COREDATAREPO => {
                    let transActionResult;
                    let mut repository = Box::new(CoreDataRepository::default());
                    match request.userFunction {
                        KindOfUserFunction::PATIENTLIST => {
                            transActionResult = async_std::task::block_on(async {
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    let result =
                                        crate::Transformation::Query::Patientlist::CreatePatientlist(
                                            &request.queries,
                                            &mut repository,
                                            &transaction
                                        ).await;
                                    if result.is_ok() {
                                        let _ = transaction.commit().await;
                                        this.repository = Some(repository);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorRepo = Box::new(
                                            ErrorRepository::new(
                                                "Error while loading patient list",
                                                Some(result.err().unwrap().to_string()).as_ref()
                                            )
                                        );
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo
                                        );

                                        this.repository = Some(errorRepo);
                                    }
                                }
                                this.repository
                            });
                            this.repository = transActionResult;
                        }
                        KindOfUserFunction::PROCESSLISTTEMPLATES => {
                            transActionResult = async_std::task::block_on(async {
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    let result =
                                        crate::Transformation::Query::ProcessListTemplate::CreateTemplateProcessList(
                                            &request.queries,
                                            &mut repository,
                                            &transaction
                                        ).await;
                                    if result.is_ok() {
                                        let _ = transaction.commit().await;
                                        this.repository = Some(repository);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorRepo = Box::new(
                                            ErrorRepository::new(
                                                "Error while loading process list templates",
                                                Some(result.err().unwrap().to_string()).as_ref()
                                            )
                                        );
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo
                                        );

                                        this.repository = Some(errorRepo);
                                    }
                                }
                                this.repository
                            });
                            this.repository = transActionResult;
                        }
                        KindOfUserFunction::PROCESSLISTBYPATIENTID => {
                            transActionResult = async_std::task::block_on(async {
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    let result =
                                        crate::Transformation::Query::ProcessListByPatientId::CreateProcessListByPatientId(
                                            &request.queries,
                                            &mut repository,
                                            &transaction
                                        ).await;
                                    if result.is_ok() {
                                        let _ = transaction.commit().await;
                                        this.repository = Some(repository);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorRepo = Box::new(
                                            ErrorRepository::new(
                                                "Error while loading process list by patient id",
                                                Some(result.err().unwrap().to_string()).as_ref()
                                            )
                                        );
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo
                                        );

                                        this.repository = Some(errorRepo);
                                    }
                                }
                                this.repository
                            });
                            this.repository = transActionResult;
                        }
                        KindOfUserFunction::FORMLISTBYPROCESSID => {
                            transActionResult = async_std::task::block_on(async {
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    let processesResult = readProcessTable(connector).await;
                                    if let Ok(processes) = processesResult.as_ref() {
                                        let result =
                                            crate::Transformation::Query::FormListByProcessId::CreateFormlistByProcessId(
                                                processes,
                                                &request.queries,
                                                &mut repository,
                                                &transaction
                                            ).await;
                                        if result.is_ok() {
                                            let _ = transaction.commit().await;
                                            this.repository = Some(repository);
                                        } else {
                                            let _ = transaction.rollback().await;
                                            let errorRepo = Box::new(
                                                ErrorRepository::new(
                                                    "Error while loading form list by process id",
                                                    Some(result.err().unwrap().to_string()).as_ref()
                                                )
                                            );
                                            logErrorMessage(
                                                function_name!(),
                                                &request.userFunction,
                                                &errorRepo
                                            );

                                            this.repository = Some(errorRepo);
                                        }
                                    }
                                }
                                this.repository
                            });
                            this.repository = transActionResult;
                        }
                        KindOfUserFunction::FORMFIELDSBYFORMID => {
                            transActionResult = async_std::task::block_on(async {
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    let processesResult = readProcessTable(connector).await;
                                    if let Ok(processes) = processesResult.as_ref() {
                                        let params = request.queries[0].split_once(';').unwrap();
                                        let username = params.0.to_string();
                                        let queries = vec![params.1.to_string()];

                                        let result =
                                            crate::Transformation::Query::FormFieldsByFormId::CreateFormFieldsByFormId(
                                                &username,
                                                processes,
                                                &queries,
                                                &mut repository,
                                                &transaction
                                            ).await;
                                        if result.is_ok() {
                                            let _ = transaction.commit().await;
                                            this.repository = Some(repository);
                                        } else {
                                            let _ = transaction.rollback().await;
                                            let errorRepo = Box::new(
                                                ErrorRepository::new(
                                                    "Error while loading form fields by form id",
                                                    Some(result.err().unwrap().to_string()).as_ref()
                                                )
                                            );
                                            logErrorMessage(
                                                function_name!(),
                                                &request.userFunction,
                                                &errorRepo
                                            );

                                            this.repository = Some(errorRepo);
                                        }
                                    }
                                }
                                this.repository
                            });
                            this.repository = transActionResult;
                        }
                        KindOfUserFunction::RECURSIVEFORMFIELDSBYFORMID => {
                            transActionResult = async_std::task::block_on(async {
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    let processesResult = readProcessTable(connector).await;
                                    if let Ok(processes) = processesResult.as_ref() {
                                        let params = request.queries[0].split_once(';').unwrap();
                                        let username = params.0.to_string();
                                        let queries = vec![params.1.to_string()];

                                        let result =
                                            crate::Transformation::Query::RecursiveFormFieldsByFormId::CreateRecursiveFormFieldsByFormId(
                                                &username,
                                                processes,
                                                &queries,
                                                &mut repository,
                                                &transaction
                                            ).await;
                                        if result.is_ok() {
                                            let _ = transaction.commit().await;
                                            this.repository = Some(repository);
                                        } else {
                                            let _ = transaction.rollback().await;
                                            let errorRepo = Box::new(
                                                ErrorRepository::new(
                                                    "Error while loading form fields by form id",
                                                    Some(result.err().unwrap().to_string()).as_ref()
                                                )
                                            );
                                            logErrorMessage(
                                                function_name!(),
                                                &request.userFunction,
                                                &errorRepo
                                            );

                                            this.repository = Some(errorRepo);
                                        }
                                    }
                                }
                                this.repository
                            });
                            this.repository = transActionResult;
                        }
                        KindOfUserFunction::VIEWBYPROCESSID => {
                            transActionResult = async_std::task::block_on(async {
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    #[cfg(feature = "support_cache")]
                                    let result =
                                        crate::Transformation::Query::ViewProcessValuesByProcessId::GetViewProcessValuesByProcessId(
                                            INSTANCE,
                                            &request.queries,
                                            &mut repository,
                                            &transaction
                                        ).await;
                                    #[cfg(feature = "no_cache_support")]
                                    let result =
                                        crate::Transformation::Query::ViewProcessValuesByProcessId::GetViewProcessValuesByProcessId(
                                            &request.queries,
                                            &mut repository,
                                            &transaction
                                        ).await;
                                    if result.is_ok() {
                                        let _ = transaction.commit().await;
                                        this.repository = Some(repository);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorRepo = Box::new(
                                            ErrorRepository::new(
                                                "Error while loading view by process id",
                                                Some(
                                                    result.as_ref().err().unwrap().to_string()
                                                ).as_ref()
                                            )
                                        );
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo
                                        );

                                        this.repository = Some(errorRepo);
                                    }
                                }
                                this.repository
                            });
                            this.repository = transActionResult;
                        }

                        _ => unimplemented!(),
                    }
                }
                KindOfRepoType::RESULTREPO => {
                    let transActionResult;
                    let mut repository = Box::new(ResultDataRepository::default());
                    match request.userFunction {
                        KindOfUserFunction::DATASETEXPORTER => {
                            transActionResult = async_std::task::block_on(async {
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    let params = request.queries[0].split_once(';').unwrap();
                                    let username = params.0.to_string();
                                    let queries = vec![params.1.to_string()];

                                    let result =
                                        crate::Transformation::Query::DBExport::DatasetExporter::DatasetExport(
                                            &username,
                                            &queries,
                                            &mut repository,
                                            &transaction
                                        ).await;
                                    if result.is_ok() {
                                        let _ = transaction.commit().await;
                                        this.repository = Some(repository);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorRepo = Box::new(
                                            ErrorRepository::new(
                                                "Error while exporting dataset",
                                                Some(result.err().unwrap().to_string()).as_ref()
                                            )
                                        );
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo
                                        );

                                        this.repository = Some(errorRepo);
                                    }
                                }
                                this.repository
                            });
                            this.repository = transActionResult;
                        }
                        KindOfUserFunction::TABLEROWCOUNT => {
                            transActionResult = async_std::task::block_on(async {
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    let result =
                                        crate::Transformation::Query::PatientRowCount::GetPatientRowCount(
                                            &request.queries,
                                            &mut repository,
                                            &transaction
                                        ).await;
                                    if result.is_ok() {
                                        let _ = transaction.commit().await;
                                        this.repository = Some(repository);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorRepo = Box::new(
                                            ErrorRepository::new(
                                                "Error while loading patient list",
                                                Some(result.err().unwrap().to_string()).as_ref()
                                            )
                                        );
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo
                                        );

                                        this.repository = Some(errorRepo);
                                    }
                                }
                                this.repository
                            });
                            this.repository = transActionResult;
                        }
                        KindOfUserFunction::VIEWBYPROCESSIDROWCOUNT => {
                            transActionResult = async_std::task::block_on(async {
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    let result =
                                        crate::Transformation::Query::ViewProcessValuesByProcessIdRowCount::GetViewProcessValuesByProcessIdRowCount(
                                            &request.queries,
                                            &mut repository,
                                            &transaction
                                        ).await;
                                    if result.is_ok() {
                                        let _ = transaction.commit().await;
                                        this.repository = Some(repository);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorRepo = Box::new(
                                            ErrorRepository::new(
                                                "Error while loading patient list",
                                                Some(result.err().unwrap().to_string()).as_ref()
                                            )
                                        );
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo
                                        );

                                        this.repository = Some(errorRepo);
                                    }
                                }
                                this.repository
                            });
                            this.repository = transActionResult;
                        }
                        _ => unimplemented!(),
                    }
                }
                _ => unimplemented!(),
            }
        }

        this
    }
}
