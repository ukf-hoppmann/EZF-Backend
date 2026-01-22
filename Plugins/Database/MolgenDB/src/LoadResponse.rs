/// Represents the response from a database load operation.
///
/// # Fields
///
/// * `repository` - An optional boxed trait object implementing `IDataRepository`, which stores the result of the database operation.
///
/// # Implementation Details
///
/// Implements the `IResponse` trait, providing access to the contained repository.
///
/// The `build` function constructs a `LoadResponse` by executing the appropriate database queries and transformations
/// based on the type of repository and user function specified in the request. It handles transactions, commits or
/// rolls back as needed, and logs errors using the provided logging utilities. If an error occurs during the database
/// operation, an `ErrorRepository` is created and stored in the response.
///
/// Supported repository types include:
/// - `CONFIGUSERGROUPREPO`
/// - `COREDATAREPO`
/// - `RESULTREPO`
///
/// Each repository type supports multiple user functions, such as loading patient lists, process lists, form lists,
/// and counting table rows. The function uses `async_std::task::block_on` to synchronously execute asynchronous database
/// operations within the build process.
///
/// # Errors
///
/// If a database operation fails, an `ErrorRepository` is created with details about the error, and the error is logged.
///
/// # Usage
///
/// Typically used as a response object for database load requests, encapsulating the result or error of the operation.
use crate::{logErrorMessage, DataAccess::ProcessReader::ProcessReader::readProcessTable};
use function_name::named;
use welds::{connections::mssql::MssqlClient, TransactStart};
use Common::Database::MsSql::Config::MsSqlConfig::Config;
use Entities::{
    Interfaces::{IDataRepository::IDataRepository, KindOfRepoType, KindOfUserFunction},
    Repositories::{
        ConfigUserGroupRepository::ConfigUserGroupRepository,
        CoreDataRepository::CoreDataRepository, ErrorRepository::ErrorRepository,
        ResultDataRepository::ResultDataRepository,
    },
};
use UseCases::{
    Interfaces::{IRequest::IRequest, IResponse::IResponse},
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
        connector: &mut MssqlClient,
        _config: &Config,
        requestRef: Box<dyn IRequest>,
    ) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("LoadResponse::".to_string() + function_name!())],
        );

        let mut this = LoadResponse::default();
        let requestOption = requestRef
            .as_ref()
            .convert()
            .downcast_ref::<LoadDatabaseRequest>();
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
                                    let result = crate::Transformation::Query::UserGroups::InitUserGroupsConfiguration(
                                        &request.queries,
                                        &mut repository,
                                        &transaction,
                                    )
                                    .await;
                                    if result.is_ok() {
                                        let _ = transaction.commit().await;
                                        this.repository = Some(repository);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorRepo = Box::new(ErrorRepository::new(
                                            "Error while initialize user groups from database",
                                            Some(result.err().unwrap().to_string()).as_ref(),
                                        ));
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo,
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
                                            &transaction,
                                        ).await;
                                    if result.is_ok() {
                                        let _ = transaction.commit().await;
                                        this.repository = Some(repository);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorRepo = Box::new(ErrorRepository::new(
                                            "Error while loading patient list",
                                            Some(result.err().unwrap().to_string()).as_ref(),
                                        ));
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo,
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
                                        &mut repository,
                                        &transaction,
                                    ).await;
                                    if result.is_ok() {
                                        let _ = transaction.commit().await;
                                        this.repository = Some(repository);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorRepo = Box::new(ErrorRepository::new(
                                            "Error while loading process list templates",
                                            Some(result.err().unwrap().to_string()).as_ref(),
                                        ));
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo,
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
                                        &transaction,
                                    ).await;
                                    if result.is_ok() {
                                        let _ = transaction.commit().await;
                                        this.repository = Some(repository);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorRepo = Box::new(ErrorRepository::new(
                                            "Error while loading process list by patient id",
                                            Some(result.err().unwrap().to_string()).as_ref(),
                                        ));
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo,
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
                                            &transaction,
                                        ).await;
                                        if result.is_ok() {
                                            let _ = transaction.commit().await;
                                            this.repository = Some(repository);
                                        } else {
                                            let _ = transaction.rollback().await;
                                            let errorRepo = Box::new(ErrorRepository::new(
                                                "Error while loading form list by process id",
                                                Some(result.err().unwrap().to_string()).as_ref(),
                                            ));
                                            logErrorMessage(
                                                function_name!(),
                                                &request.userFunction,
                                                &errorRepo,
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
                                        let result =
                                        crate::Transformation::Query::FormFieldsByFormId::CreateFormFieldsByFormId(
                                            processes,
                                            &request.queries,
                                            &mut repository,
                                            &transaction,
                                        ).await;
                                        if result.is_ok() {
                                            let _ = transaction.commit().await;
                                            this.repository = Some(repository);
                                        } else {
                                            let _ = transaction.rollback().await;
                                            let errorRepo = Box::new(ErrorRepository::new(
                                                "Error while loading form fields by form id",
                                                Some(result.err().unwrap().to_string()).as_ref(),
                                            ));
                                            logErrorMessage(
                                                function_name!(),
                                                &request.userFunction,
                                                &errorRepo,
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
                                    // let processesResult = readProcessTable(connector).await;
                                    // if let Ok(processes) = processesResult.as_ref() {
                                    // let result =
                                    //         crate::Transformation::Query::ViewByProcessId::CreateViewByProcessId(
                                    //             processes,
                                    //             &request.queries,
                                    //             &mut repository,
                                    //             &transaction,
                                    //         )
                                    //         .await;
                                    let result = crate::Transformation::Query::ViewProcessValuesByProcessId::GetViewProcessValuesByProcessId(
                                        &request.queries,
                                        &mut repository,
                                        &transaction,
                                    )
                                    .await;
                                    if result.is_ok() {
                                        let _ = transaction.commit().await;
                                        this.repository = Some(repository);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorRepo = Box::new(ErrorRepository::new(
                                            "Error while loading view by process id",
                                            Some(result.as_ref().err().unwrap().to_string())
                                                .as_ref(),
                                        ));
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo,
                                        );

                                        this.repository = Some(errorRepo);
                                    }
                                    //                                    }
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
                        KindOfUserFunction::TABLEROWCOUNT => {
                            transActionResult = async_std::task::block_on(async {
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    let result =
                                        crate::Transformation::Query::TableRowCount::GetTableRowCount(
                                            &request.queries,
                                            &mut repository,
                                            &transaction,
                                        ).await;
                                    if result.is_ok() {
                                        let _ = transaction.commit().await;
                                        this.repository = Some(repository);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorRepo = Box::new(ErrorRepository::new(
                                            "Error while loading patient list",
                                            Some(result.err().unwrap().to_string()).as_ref(),
                                        ));
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo,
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
                                    //let processesResult = readProcessTable(connector).await;
                                    //if let Ok(processes) = processesResult.as_ref() {
                                    // let result = crate::Transformation::Query::ViewbyProcessIdRowCount::GetViewByProcessIdRowCount(
                                    //     processes,
                                    //     &request.queries,
                                    //     &mut repository,
                                    //     &transaction,
                                    // )
                                    // .await;
                                    let result = crate::Transformation::Query::ViewProcessValuesByProcessIdRowCount::GetViewProcessValuesByProcessIdRowCount(
                                            &request.queries,
                                            &mut repository,
                                            &transaction,
                                        )
                                        .await;
                                    if result.is_ok() {
                                        let _ = transaction.commit().await;
                                        this.repository = Some(repository);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorRepo = Box::new(ErrorRepository::new(
                                            "Error while loading patient list",
                                            Some(result.err().unwrap().to_string()).as_ref(),
                                        ));
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo,
                                        );

                                        this.repository = Some(errorRepo);
                                        //}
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
