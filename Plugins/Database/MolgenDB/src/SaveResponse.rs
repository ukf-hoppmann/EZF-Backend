/// Represents the response from a database save operation.
///
/// This struct is used to encapsulate the result of a save operation to the database,
/// including any repository that was affected or created as a result of the operation.
/// It implements the `IResponse` trait, allowing consumers to check for the presence
/// of a repository and retrieve it if available.
///
/// # Fields
/// - `repository`: An optional boxed trait object implementing `IDataRepository`, representing
///   the repository affected by the save operation.
///
/// # Methods
/// - `build`: Constructs a `SaveResponse` based on the provided request, database connector,
///   and configuration. Handles different repository types and user functions, performing
///   the appropriate database operations (such as inserting or updating forms, patients,
///   users, or importing datasets). Handles transaction management, error logging, and
///   cache notification (if enabled).
///
/// # Features
/// - If the `support_cache` feature is enabled, cache invalidation is triggered after
///   successful data modifications.
///
/// # Errors
/// - In case of errors during database operations or transaction management, the response
///   will contain an error repository with detailed error information.
///
/// # Usage
/// Typically used internally by the save use case to return the outcome of a save request.
use crate::logErrorMessage;
#[cfg(feature = "support_cache")]
use crate::{
    Filtering::CachedFilterManager::ViewCacheFactory::{ notify_dataset_changed, SingletonReader },
};
use function_name::named;
#[cfg(feature = "support_cache")]
use std::sync::OnceLock;
use uuid::Uuid;
use welds::{ connections::mssql::MssqlClient, TransactStart };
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
            &[&("SaveResponse::".to_string() + function_name!())]
        );

        let mut this = SaveResponse::default();
        let requestOption = requestRef.as_ref().convert().downcast_ref::<SaveDatabaseRequest>();
        if let Some(request) = requestOption {
            let params = request.queries[0].split_once(';').unwrap();
            let username = params.0.to_string();
            let queries = vec![params.1.to_string()];
            // #[cfg(feature = "support_cache")]
            // let systemuser = Infrastructure::MainSetup::MainConfigFactory::getConfig().systemuser;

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
                                            &transaction
                                        ).await;
                                    if updatingResult.is_ok() {
                                        let _ = transaction.commit().await;
                                        this.repository = Some(repository);
                                        #[cfg(feature = "support_cache")]
                                        notify_dataset_changed(INSTANCE, &username, true);
                                        //notify_dataset_changed(INSTANCE, &systemuser, true);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorResult = updatingResult.err().unwrap().to_string();
                                        let persist = Box::new(PersistData {
                                            data: None,
                                            error: Some(Entities::Data::Error::ErrorData {
                                                userMessage: "Error while persisting form data.".to_string(),
                                                detailedMessage: Some(errorResult.clone()),
                                            }),
                                        });

                                        let mut errorRepo = Box::new(ErrorRepository::default());
                                        errorRepo.error = Some(
                                            Box::new(persist.error.as_ref().unwrap().clone())
                                        );
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo
                                        );

                                        repository.persistence = Some(persist);
                                        this.repository = Some(repository);
                                    }
                                } else {
                                    let persist = Box::new(PersistData {
                                        data: None,
                                        error: Some(Entities::Data::Error::ErrorData {
                                            userMessage: "Error while starting transaction.".to_string(),
                                            detailedMessage: Some(
                                                transactionResult
                                                    .as_ref()
                                                    .err()
                                                    .unwrap()
                                                    .to_string()
                                            ),
                                        }),
                                    });

                                    let mut errorRepo = Box::new(ErrorRepository::default());
                                    errorRepo.error = Some(
                                        Box::new(persist.error.as_ref().unwrap().clone())
                                    );
                                    logErrorMessage(
                                        function_name!(),
                                        &request.userFunction,
                                        &errorRepo
                                    );

                                    repository.persistence = Some(persist);
                                    this.repository = Some(repository);
                                }
                                this
                            });
                        }
                        KindOfUserFunction::RECURSIVEFORMBYPATIENTID => {
                            this = async_std::task::block_on(async {
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    let updatingResult =
                                        crate::Transformation::Write::RecursiveFormUpdater::InsertOrUpdateRecursiveForm(
                                            &username,
                                            &queries,
                                            &mut repository,
                                            &transaction
                                        ).await;
                                    if updatingResult.is_ok() {
                                        let _ = transaction.commit().await;
                                        this.repository = Some(repository);
                                        #[cfg(feature = "support_cache")]
                                        notify_dataset_changed(INSTANCE, &username, true);
                                        //notify_dataset_changed(INSTANCE, &systemuser, true);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorResult = updatingResult.err().unwrap().to_string();
                                        let persist = Box::new(PersistData {
                                            data: None,
                                            error: Some(Entities::Data::Error::ErrorData {
                                                userMessage: "Error while persisting recursive form data.".to_string(),
                                                detailedMessage: Some(errorResult.clone()),
                                            }),
                                        });

                                        let mut errorRepo = Box::new(ErrorRepository::default());
                                        errorRepo.error = Some(
                                            Box::new(persist.error.as_ref().unwrap().clone())
                                        );
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo
                                        );

                                        repository.persistence = Some(persist);
                                        this.repository = Some(repository);
                                    }
                                } else {
                                    let persist = Box::new(PersistData {
                                        data: None,
                                        error: Some(Entities::Data::Error::ErrorData {
                                            userMessage: "Error while starting transaction.".to_string(),
                                            detailedMessage: Some(
                                                transactionResult
                                                    .as_ref()
                                                    .err()
                                                    .unwrap()
                                                    .to_string()
                                            ),
                                        }),
                                    });

                                    let mut errorRepo = Box::new(ErrorRepository::default());
                                    errorRepo.error = Some(
                                        Box::new(persist.error.as_ref().unwrap().clone())
                                    );
                                    logErrorMessage(
                                        function_name!(),
                                        &request.userFunction,
                                        &errorRepo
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
                                        crate::Transformation::Write::PatientUpdater::InsertOrUpdatePatient(
                                            &username,
                                            &queries,
                                            &mut repository,
                                            &transaction
                                        ).await;
                                    if updatingResult.is_ok() {
                                        let _ = transaction.commit().await;
                                        this.repository = Some(repository);
                                        #[cfg(feature = "support_cache")]
                                        notify_dataset_changed(INSTANCE, &username, true);
                                        //notify_dataset_changed(INSTANCE, &systemuser, true);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorResult = updatingResult.err().unwrap().to_string();
                                        let persist = Box::new(PersistData {
                                            data: None,
                                            error: Some(Entities::Data::Error::ErrorData {
                                                userMessage: "Error while persisting patient data.".to_string(),
                                                detailedMessage: Some(errorResult.clone()),
                                            }),
                                        });

                                        let mut errorRepo = Box::new(ErrorRepository::default());
                                        errorRepo.error = Some(
                                            Box::new(persist.error.as_ref().unwrap().clone())
                                        );
                                        logErrorMessage(
                                            function_name!(),
                                            &request.userFunction,
                                            &errorRepo
                                        );

                                        repository.persistence = Some(persist);
                                        this.repository = Some(repository);
                                    }
                                } else {
                                    let persist = Box::new(PersistData {
                                        data: None,
                                        error: Some(Entities::Data::Error::ErrorData {
                                            userMessage: "Error while starting transaction.".to_string(),
                                            detailedMessage: Some(
                                                transactionResult
                                                    .as_ref()
                                                    .err()
                                                    .unwrap()
                                                    .to_string()
                                            ),
                                        }),
                                    });

                                    let mut errorRepo = Box::new(ErrorRepository::default());
                                    errorRepo.error = Some(
                                        Box::new(persist.error.as_ref().unwrap().clone())
                                    );
                                    logErrorMessage(
                                        function_name!(),
                                        &request.userFunction,
                                        &errorRepo
                                    );

                                    repository.persistence = Some(persist);
                                    this.repository = Some(repository);
                                }
                                this
                            });
                        }
                        KindOfUserFunction::PERSISTALLPATIENTSFORANALYSIS => {
                            let errorRepo = Box::new(
                                ErrorRepository::new(
                                    "Analyse database feature has not been activated",
                                    None
                                )
                            );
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
                        KindOfUserFunction::DATASETIMPORTER => {
                            affectedRows = async_std::task::block_on(async {
                                let mut affRows = 0xffffffff;
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    let updatingResult =
                                        crate::Transformation::Write::DBImport::DatasetImporter::DatasetImport(
                                            &username,
                                            &queries,
                                            &transaction
                                        ).await;
                                    if let Ok(updatedRows) = updatingResult {
                                        let _ = transaction.commit().await;
                                        affRows = updatedRows;
                                        #[cfg(feature = "support_cache")]
                                        notify_dataset_changed(INSTANCE, &username, true);
                                        //notify_dataset_changed(INSTANCE, &systemuser, true);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorRepo = Box::new(
                                            ErrorRepository::new(
                                                "Error while importing patient and process datasets",
                                                Some(
                                                    updatingResult.err().unwrap().to_string()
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
                                } else {
                                    let errorRepo = Box::new(
                                        ErrorRepository::new(
                                            "Error while starting transaction.",
                                            Some(
                                                transactionResult.err().unwrap().to_string()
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
                                affRows
                            });
                        }
                        KindOfUserFunction::PROCSSTEMPLATEIMPORTER => {
                            affectedRows = async_std::task::block_on(async {
                                let mut affRows = 0xffffffff;
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    let updatingResult =
                                        crate::Transformation::Write::DBImport::ProcessTemplatesLoader::LoadProcessTemplates(
                                            &username,
                                            &queries,
                                            &transaction
                                        ).await;
                                    if let Ok(updatedRows) = updatingResult {
                                        let _ = transaction.commit().await;
                                        affRows = updatedRows;
                                        #[cfg(feature = "support_cache")]
                                        notify_dataset_changed(INSTANCE, &username, true);
                                        //notify_dataset_changed(INSTANCE, &systemuser, true);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorRepo = Box::new(
                                            ErrorRepository::new(
                                                "Error while persisting process templates",
                                                Some(
                                                    updatingResult.err().unwrap().to_string()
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
                                } else {
                                    let errorRepo = Box::new(
                                        ErrorRepository::new(
                                            "Error while starting transaction.",
                                            Some(
                                                transactionResult.err().unwrap().to_string()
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
                                affRows
                            });
                        }
                        KindOfUserFunction::SINGLEUSER => {
                            affectedRows = async_std::task::block_on(async {
                                let mut affRows = 0xffffffff;
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    let updatingResult =
                                        crate::Transformation::Write::UserUpdater::InsertOrUpdateUser(
                                            &username,
                                            &queries,
                                            &transaction
                                        ).await;
                                    if let Ok(updatedRows) = updatingResult {
                                        let _ = transaction.commit().await;
                                        affRows = updatedRows;
                                        #[cfg(feature = "support_cache")]
                                        notify_dataset_changed(INSTANCE, &username, true);
                                        //notify_dataset_changed(INSTANCE, &systemuser, true);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let errorRepo = Box::new(
                                            ErrorRepository::new(
                                                "Error while persisting user",
                                                Some(
                                                    updatingResult.err().unwrap().to_string()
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
                                } else {
                                    let errorRepo = Box::new(
                                        ErrorRepository::new(
                                            "Error while starting transaction.",
                                            Some(
                                                transactionResult.err().unwrap().to_string()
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
