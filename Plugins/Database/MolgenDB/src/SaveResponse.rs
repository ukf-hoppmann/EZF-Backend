/// Imports the `named` attribute macro from the `function_name` crate.
///
/// The `named` macro can be used to annotate functions, allowing access to the function's name
/// at runtime via the `function_name!()` macro. This is useful for logging, debugging, or
/// tracing purposes where the function's name is required.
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
                                                &updatingResult.err().unwrap().to_string(),
                                            )));
                                        this.repository = Some(errorRepo);
                                    }
                                } else {
                                    let mut errorRepo = Box::new(ErrorRepository::default());
                                    errorRepo.error =
                                        Some(Box::new(Entities::Data::Error::ErrorData::new(
                                            &transactionResult.err().unwrap().to_string(),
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
                                                &updatingResult.err().unwrap().to_string(),
                                            )));
                                        this.repository = Some(errorRepo);
                                    }
                                } else {
                                    let mut errorRepo = Box::new(ErrorRepository::default());
                                    errorRepo.error =
                                        Some(Box::new(Entities::Data::Error::ErrorData::new(
                                            &transactionResult.err().unwrap().to_string(),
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
                                                &updatingResult.err().unwrap().to_string(),
                                            )));
                                        this.repository = Some(errorRepo);
                                    }
                                } else {
                                    let mut errorRepo = Box::new(ErrorRepository::default());
                                    errorRepo.error =
                                        Some(Box::new(Entities::Data::Error::ErrorData::new(
                                            &transactionResult.err().unwrap().to_string(),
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
                                                &updatingResult.err().unwrap().to_string(),
                                            )));
                                        this.repository = Some(errorRepo);
                                    }
                                } else {
                                    let mut errorRepo = Box::new(ErrorRepository::default());
                                    errorRepo.error =
                                        Some(Box::new(Entities::Data::Error::ErrorData::new(
                                            &transactionResult.err().unwrap().to_string(),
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
                                                &updatingResult.err().unwrap().to_string(),
                                            )));
                                        this.repository = Some(errorRepo);
                                    }
                                } else {
                                    let mut errorRepo = Box::new(ErrorRepository::default());
                                    errorRepo.error =
                                        Some(Box::new(Entities::Data::Error::ErrorData::new(
                                            &transactionResult.err().unwrap().to_string(),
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
