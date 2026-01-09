/// Represents the response after attempting to save data to the database.
///
/// This struct is used to encapsulate the result of a save operation, including
/// the repository that was used or affected. It provides methods to check if a
/// repository is present and to retrieve it.
///
/// # Fields
/// - `repository`: An optional boxed trait object implementing `IDataRepository`,
///   representing the repository involved in the save operation.
///
/// # Implementations
/// - Implements the `IResponse` trait, allowing consumers to check for and access
///   the repository.
/// - Provides a `build` function to construct a `SaveResponse` based on the
///   provided database connector, configuration, and request. This function
///   handles different repository and user function types, manages transactions,
///   and logs errors as needed.
///
/// # Usage
/// Typically used as the response type for save operations in the database layer,
/// encapsulating both success and error information.
use function_name::named;
use uuid::Uuid;
use welds::{connections::mssql::MssqlClient, TransactStart};
use Common::Database::MsSql::Config::MsSqlConfig::Config;
use Entities::{
    Data::{PersistCore::PersistData, Result::ResultData},
    Interfaces::{IDataRepository::IDataRepository, KindOfRepoType, KindOfUserFunction},
    Repositories::{
        ErrorRepository::ErrorRepository, PersistDataRepository::PersistDataRepository,
        ResultDataRepository::ResultDataRepository,
    },
};
use UseCases::{
    Interfaces::{IRequest::IRequest, IResponse::IResponse},
    Requests::SaveDatabaseRequest::SaveDatabaseRequest,
};

use crate::logErrorMessage;

/*
 * This struct represents the database response
 */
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
        let response = self.repository.as_ref().unwrap();
        response.as_ref()
    }
}

impl SaveResponse {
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
            &[&("SaveResponse::".to_string() + function_name!())],
        );

        let mut this = SaveResponse::default();
        let requestOption = requestRef
            .as_ref()
            .convert()
            .downcast_ref::<SaveDatabaseRequest>();
        if let Some(request) = requestOption {
            let params = request.queries[0].split_once(';').unwrap();
            let username = params.0.to_string();
            let queries = vec![params.1.to_string()];
            match request.repository {
                KindOfRepoType::PERSISTREPO => {
                    let mut repository = Box::new(PersistDataRepository::default());
                    match request.userFunction {
                        KindOfUserFunction::FORMBYPATIENTID => {
                            this = async_std::task::block_on(async {
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    let updatingResult =
                                    crate::Transformation::Write::FormUpdater::InsertOrUpdateForm(
                                        &username,
                                        &queries,
                                        &mut repository,
                                        &transaction,
                                    )
                                    .await;
                                    if updatingResult.is_ok() {
                                        let _ = transaction.commit().await;
                                        this.repository = Some(repository);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorResult = updatingResult.err().unwrap().to_string();
                                        let persist = Box::new(PersistData {
                                            data: None,
                                            error: Some(Entities::Data::Error::ErrorData {
                                                userMessage: "Insert or update form has failed."
                                                    .to_string(),
                                                detailedMessage: Some(errorResult.clone()),
                                            }),
                                        });

                                        let mut errorRepo = Box::new(ErrorRepository::default());
                                        errorRepo.error =
                                            Some(Box::new(persist.error.as_ref().unwrap().clone()));
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo,
                                        );

                                        repository.persistence = Some(persist);
                                        this.repository = Some(repository);
                                    }
                                } else {
                                    let persist = Box::new(PersistData {
                                        data: None,
                                        error: Some(Entities::Data::Error::ErrorData {
                                            userMessage: "Error while starting transaction."
                                                .to_string(),
                                            detailedMessage: Some(
                                                transactionResult
                                                    .as_ref()
                                                    .err()
                                                    .unwrap()
                                                    .to_string(),
                                            ),
                                        }),
                                    });

                                    let mut errorRepo = Box::new(ErrorRepository::default());
                                    errorRepo.error =
                                        Some(Box::new(persist.error.as_ref().unwrap().clone()));
                                    logErrorMessage(
                                        function_name!(),
                                        &request.userFunction,
                                        &errorRepo,
                                    );

                                    repository.persistence = Some(persist);
                                    this.repository = Some(repository);
                                }
                                this
                            });
                        }
                        KindOfUserFunction::SINGLEPATIENT => {
                            this = async_std::task::block_on(async {
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    let updatingResult =
                                        crate::Transformation::Write::PatientUpdater::InsertOrUpdatePatient(&username, &queries, &mut repository, &transaction).await;
                                    if updatingResult.is_ok() {
                                        let _ = transaction.commit().await;
                                        this.repository = Some(repository);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorResult = updatingResult.err().unwrap().to_string();
                                        let persist = Box::new(PersistData {
                                            data: None,
                                            error: Some(Entities::Data::Error::ErrorData {
                                                userMessage: "Insert or update patient has failed."
                                                    .to_string(),
                                                detailedMessage: Some(errorResult.clone()),
                                            }),
                                        });

                                        let mut errorRepo = Box::new(ErrorRepository::default());
                                        errorRepo.error =
                                            Some(Box::new(persist.error.as_ref().unwrap().clone()));
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo,
                                        );

                                        repository.persistence = Some(persist);
                                        this.repository = Some(repository);
                                    }
                                } else {
                                    let persist = Box::new(PersistData {
                                        data: None,
                                        error: Some(Entities::Data::Error::ErrorData {
                                            userMessage: "Error while starting transaction."
                                                .to_string(),
                                            detailedMessage: Some(
                                                transactionResult
                                                    .as_ref()
                                                    .err()
                                                    .unwrap()
                                                    .to_string(),
                                            ),
                                        }),
                                    });

                                    let mut errorRepo = Box::new(ErrorRepository::default());
                                    errorRepo.error =
                                        Some(Box::new(persist.error.as_ref().unwrap().clone()));
                                    logErrorMessage(
                                        function_name!(),
                                        &request.userFunction,
                                        &errorRepo,
                                    );

                                    repository.persistence = Some(persist);
                                    this.repository = Some(repository);
                                }
                                this
                            });
                        }
                        #[cfg(feature = "analysis_db")]
                        KindOfUserFunction::PERSISTALLPATIENTSFORANALYSIS => {
                            this = async_std::task::block_on(async {
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    let updatingResult = crate::Transformation::Write::Analysis::PersistAllPatient::PersistAllPatientsForDatabaseAnalysis(
                                        &username,
                                        &queries,
                                        &mut repository,
                                        &transaction,
                                    )
                                    .await;
                                    if updatingResult.is_ok() {
                                        let _ = transaction.commit().await;
                                        this.repository = Some(repository);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorResult = updatingResult.err().unwrap().to_string();
                                        let persist = Box::new(PersistData {
                                            data: None,
                                            error: Some(Entities::Data::Error::ErrorData {
                                                userMessage:
                                                    "Persist all patients for debug has failed."
                                                        .to_string(),
                                                detailedMessage: Some(errorResult.clone()),
                                            }),
                                        });

                                        let mut errorRepo = Box::new(ErrorRepository::default());
                                        errorRepo.error =
                                            Some(Box::new(persist.error.as_ref().unwrap().clone()));
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo,
                                        );

                                        repository.persistence = Some(persist);
                                        this.repository = Some(repository);
                                    }
                                } else {
                                    let persist = Box::new(PersistData {
                                        data: None,
                                        error: Some(Entities::Data::Error::ErrorData {
                                            userMessage: "Error while starting transaction."
                                                .to_string(),
                                            detailedMessage: Some(
                                                transactionResult
                                                    .as_ref()
                                                    .err()
                                                    .unwrap()
                                                    .to_string(),
                                            ),
                                        }),
                                    });

                                    let mut errorRepo = Box::new(ErrorRepository::default());
                                    errorRepo.error =
                                        Some(Box::new(persist.error.as_ref().unwrap().clone()));
                                    logErrorMessage(
                                        function_name!(),
                                        &request.userFunction,
                                        &errorRepo,
                                    );

                                    repository.persistence = Some(persist);
                                    this.repository = Some(repository);
                                }
                                this
                            });
                        }
                        #[cfg(feature = "no_analysis_db")]
                        KindOfUserFunction::PERSISTALLPATIENTSFORANALYSIS => {
                            let errorRepo = Box::new(ErrorRepository::new(
                                "Analyse database feature has not been activated",
                                None,
                            ));
                            logErrorMessage(function_name!(), &request.userFunction, &errorRepo);
                            this.repository = Some(errorRepo);
                        }
                        _ => unimplemented!(),
                    }
                }
                KindOfRepoType::RESULTREPO => {
                    let affectedRows;
                    let mut repository = Box::new(ResultDataRepository::default());
                    match request.userFunction {
                        KindOfUserFunction::DATASETLOADER => {
                            affectedRows = async_std::task::block_on(async {
                                let mut affRows = 0xffffffff;
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    let updatingResult =
                                        crate::Transformation::Write::DBLoader::PatientsAndProcessDatasetsLoader::LoadPatientAndProcessDatasets(
                                            &username,
                                            &queries,
                                            &transaction,
                                        )
                                        .await;
                                    if let Ok(updatedRows) = updatingResult {
                                        let _ = transaction.commit().await;
                                        affRows = updatedRows;
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorRepo = Box::new(ErrorRepository::new(
                                            "Error while loading patient and process datasets",
                                            Some(updatingResult.err().unwrap().to_string())
                                                .as_ref(),
                                        ));
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo,
                                        );

                                        this.repository = Some(errorRepo);
                                    }
                                } else {
                                    let errorRepo = Box::new(ErrorRepository::new(
                                        "Error while starting transaction.",
                                        Some(transactionResult.err().unwrap().to_string()).as_ref(),
                                    ));
                                    logErrorMessage(
                                        function_name!(),
                                        &request.userFunction,
                                        &errorRepo,
                                    );

                                    this.repository = Some(errorRepo);
                                }
                                affRows
                            });
                        }
                        KindOfUserFunction::PROCSSTEMPLATELOADER => {
                            affectedRows = async_std::task::block_on(async {
                                let mut affRows = 0xffffffff;
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    let updatingResult =
                                        crate::Transformation::Write::DBLoader::ProcessTemplatesLoader::LoadProcessTemplates(
                                            &username,
                                            &queries,
                                            &transaction,
                                        )
                                        .await;
                                    if let Ok(updatedRows) = updatingResult {
                                        let _ = transaction.commit().await;
                                        affRows = updatedRows;
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorRepo = Box::new(ErrorRepository::new(
                                            "Error while loading process templates",
                                            Some(updatingResult.err().unwrap().to_string())
                                                .as_ref(),
                                        ));
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo,
                                        );

                                        this.repository = Some(errorRepo);
                                    }
                                } else {
                                    let errorRepo = Box::new(ErrorRepository::new(
                                        "Error while starting transaction.",
                                        Some(transactionResult.err().unwrap().to_string()).as_ref(),
                                    ));
                                    logErrorMessage(
                                        function_name!(),
                                        &request.userFunction,
                                        &errorRepo,
                                    );

                                    this.repository = Some(errorRepo);
                                }
                                affRows
                            });
                        }
                        KindOfUserFunction::SINGLEUSER => {
                            affectedRows = async_std::task::block_on(async {
                                let mut affRows = 0xffffffff;
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    let updatingResult =
                                        crate::Transformation::Write::UserUpdater::InsertOrUpdateUser(&username, &queries, &transaction).await;
                                    if let Ok(updatedRows) = updatingResult {
                                        let _ = transaction.commit().await;
                                        affRows = updatedRows;
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorRepo = Box::new(ErrorRepository::new(
                                            "Error while inserting or updating user",
                                            Some(updatingResult.err().unwrap().to_string())
                                                .as_ref(),
                                        ));
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo,
                                        );

                                        this.repository = Some(errorRepo);
                                    }
                                } else {
                                    let errorRepo = Box::new(ErrorRepository::new(
                                        "Error while starting transaction.",
                                        Some(transactionResult.err().unwrap().to_string()).as_ref(),
                                    ));
                                    logErrorMessage(
                                        function_name!(),
                                        &request.userFunction,
                                        &errorRepo,
                                    );

                                    this.repository = Some(errorRepo);
                                }
                                affRows
                            });
                        }
                        _ => unimplemented!(),
                    }

                    if affectedRows != 0xffffffff {
                        let resultData = Box::new(ResultData {
                            id: Uuid::default(),
                            result: format!("{} rows affected.", affectedRows),
                        });
                        repository.result = Some(resultData);
                        this.repository = Some(repository);
                    }
                }
                _ => unimplemented!(),
            }
        }

        this
    }
}
