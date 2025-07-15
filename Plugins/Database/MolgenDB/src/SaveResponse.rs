/// Represents the response after attempting to save data to the database.
///
/// # Fields
/// - `repository`: Optionally holds a boxed repository implementing `IDataRepository` that contains the result or error information.
///
/// # Implementation Details
/// Implements the `IResponse` trait, providing access to the underlying repository.
///
/// # Methods
/// - `build`: Constructs a `SaveResponse` by processing the provided request, executing the appropriate database operation based on the request type and user function, and handling transactions and errors accordingly. The resulting repository (success or error) is stored in the response.
use function_name::named;
use uuid::Uuid;
use welds::{connections::mssql::MssqlClient, TransactStart};
use Common::Database::MsSql::Config::MsSqlConfig::Config;
use Entities::{
    Data::Result::ResultData,
    Interfaces::{IDataRepository::IDataRepository, KindOfRepoType, KindOfUserFunction},
    Repositories::{ErrorRepository::ErrorRepository, ResultDataRepository::ResultDataRepository},
};
use UseCases::{
    Interfaces::{IRequest::IRequest, IResponse::IResponse},
    Requests::SaveDatabaseRequest::SaveDatabaseRequest,
};

/*
 * This struct represents the database response
 */
#[repr(C)]
#[derive(Default)]
pub(crate) struct SaveResponse {
    /*
     * This field is used to store the repository
     */
    pub(crate) repository: Option<Box<dyn IDataRepository>>,
}

/*
* This implementation is used to implement the Load struct
*/
impl IResponse for SaveResponse {
    /*
     * This function is used to get the repository
     */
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
                                        let mut errorRepo = Box::new(ErrorRepository::default());
                                        errorRepo.error =
                                            Some(Box::new(Entities::Data::Error::ErrorData::new(
                                                "Error while loading patient and process datasets.",
                                                Some(&updatingResult.err().unwrap().to_string()),
                                            )));
                                        this.repository = Some(errorRepo);
                                    }
                                } else {
                                    let mut errorRepo = Box::new(ErrorRepository::default());
                                    errorRepo.error =
                                        Some(Box::new(Entities::Data::Error::ErrorData::new(
                                            "Error while starting transaction.",
                                            Some(&transactionResult.err().unwrap().to_string()),
                                        )));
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
                                        let mut errorRepo = Box::new(ErrorRepository::default());
                                        errorRepo.error =
                                            Some(Box::new(Entities::Data::Error::ErrorData::new(
                                                "Error while loading process templates.",
                                                Some(&updatingResult.err().unwrap().to_string()),
                                            )));
                                        this.repository = Some(errorRepo);
                                    }
                                } else {
                                    let mut errorRepo = Box::new(ErrorRepository::default());
                                    errorRepo.error =
                                        Some(Box::new(Entities::Data::Error::ErrorData::new(
                                            "Error while starting transaction.",
                                            Some(&transactionResult.err().unwrap().to_string()),
                                        )));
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
                                        let mut errorRepo = Box::new(ErrorRepository::default());
                                        errorRepo.error =
                                            Some(Box::new(Entities::Data::Error::ErrorData::new(
                                                "Error while inserting or updating user.",
                                                Some(&updatingResult.err().unwrap().to_string()),
                                            )));
                                        this.repository = Some(errorRepo);
                                    }
                                } else {
                                    let mut errorRepo = Box::new(ErrorRepository::default());
                                    errorRepo.error =
                                        Some(Box::new(Entities::Data::Error::ErrorData::new(
                                            "Error while starting transaction.",
                                            Some(&transactionResult.err().unwrap().to_string()),
                                        )));
                                    this.repository = Some(errorRepo);
                                }
                                affRows
                            });
                        }
                        KindOfUserFunction::SINGLEPATIENT => {
                            affectedRows = async_std::task::block_on(async {
                                let mut affRows = 0xffffffff;
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    let updatingResult =
                                        crate::Transformation::Write::PatientUpdater::InsertOrUpdatePatient(&username, &queries, &transaction).await;
                                    if let Ok(updatedRows) = updatingResult {
                                        let _ = transaction.commit().await;
                                        affRows = updatedRows;
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let mut errorRepo = Box::new(ErrorRepository::default());
                                        errorRepo.error =
                                            Some(Box::new(Entities::Data::Error::ErrorData::new(
                                                "Error while inserting or updating patient.",
                                                Some(&updatingResult.err().unwrap().to_string()),
                                            )));
                                        this.repository = Some(errorRepo);
                                    }
                                } else {
                                    let mut errorRepo = Box::new(ErrorRepository::default());
                                    errorRepo.error =
                                        Some(Box::new(Entities::Data::Error::ErrorData::new(
                                            "Error while starting transaction.",
                                            Some(&transactionResult.err().unwrap().to_string()),
                                        )));
                                    this.repository = Some(errorRepo);
                                }
                                affRows
                            });
                        }
                        KindOfUserFunction::FORMBYPATIENTID => {
                            affectedRows = async_std::task::block_on(async {
                                let mut affRows = 0xffffffff;
                                let transactionResult = connector.begin().await;
                                if let Ok(transaction) = transactionResult {
                                    let updatingResult =
                                    crate::Transformation::Write::FormUpdater::InsertOrUpdateForm(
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
                                        let mut errorRepo = Box::new(ErrorRepository::default());
                                        errorRepo.error =
                                            Some(Box::new(Entities::Data::Error::ErrorData::new(
                                                "Error while inserting or updating form.",
                                                Some(&updatingResult.err().unwrap().to_string()),
                                            )));
                                        this.repository = Some(errorRepo);
                                    }
                                } else {
                                    let mut errorRepo = Box::new(ErrorRepository::default());
                                    errorRepo.error =
                                        Some(Box::new(Entities::Data::Error::ErrorData::new(
                                            "Error while starting transaction.",
                                            Some(&transactionResult.err().unwrap().to_string()),
                                        )));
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
