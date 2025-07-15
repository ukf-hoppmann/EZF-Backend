/// Imports the `named` attribute macro from the `function_name` crate, which allows you to retrieve
/// the name of the current function at runtime. This can be useful for logging, debugging, or
/// tracing purposes by providing contextual information about where code is being executed.
use function_name::named;
use welds::{connections::mssql::MssqlClient, TransactStart};
use Common::Database::MsSql::Config::MsSqlConfig::Config;
use Entities::{
    Interfaces::{IDataRepository::IDataRepository, KindOfRepoType, KindOfUserFunction},
    Repositories::{CoreDataRepository::CoreDataRepository, ErrorRepository::ErrorRepository},
};
use UseCases::{
    Interfaces::{IRequest::IRequest, IResponse::IResponse},
    Requests::LoadDatabaseRequest::LoadDatabaseRequest,
};

/*
 * This struct represents the database response
 */
#[repr(C)]
#[derive(Default)]
pub(crate) struct LoadResponse {
    /*
     * This field is used to store the repository
     */
    pub(crate) repository: Option<Box<dyn IDataRepository>>,
}

/*
* This implementation is used to implement the Load struct
*/
impl IResponse for LoadResponse {
    /*
     * This function is used to get the repository
     */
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
                                        let mut errorRepo = Box::new(ErrorRepository::default());
                                        errorRepo.error =
                                            Some(Box::new(Entities::Data::Error::ErrorData::new(
                                                "Error while loading patient list.",
                                                Some(&result.err().unwrap().to_string()),
                                            )));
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
                                        let mut errorRepo = Box::new(ErrorRepository::default());
                                        errorRepo.error =
                                            Some(Box::new(Entities::Data::Error::ErrorData::new(
                                                "Error while loading process list templates.",
                                                Some(&result.err().unwrap().to_string()),
                                            )));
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
                                        let mut errorRepo = Box::new(ErrorRepository::default());
                                        errorRepo.error =
                                            Some(Box::new(Entities::Data::Error::ErrorData::new(
                                                "Error while loading process list by patient id.",
                                                Some(&result.err().unwrap().to_string()),
                                            )));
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
                                    let result =
                                    crate::Transformation::Query::FormListByProcessId::CreateFormlistByProcessId(
                                        &request.queries,
                                        &mut repository,
                                        &transaction,
                                    ).await;
                                    if result.is_ok() {
                                        let _ = transaction.commit().await;
                                        this.repository = Some(repository);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let mut errorRepo = Box::new(ErrorRepository::default());
                                        errorRepo.error =
                                            Some(Box::new(Entities::Data::Error::ErrorData::new(
                                                "Error while loading form list by process id.",
                                                Some(&result.err().unwrap().to_string()),
                                            )));
                                        this.repository = Some(errorRepo);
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
                                    let result =
                                    crate::Transformation::Query::FormFieldsByFormId::CreateFormFieldsByFormId(
                                        &request.queries,
                                        &mut repository,
                                        &transaction,
                                    ).await;
                                    if result.is_ok() {
                                        let _ = transaction.commit().await;
                                        this.repository = Some(repository);
                                    } else {
                                        let _ = transaction.rollback().await;
                                        let mut errorRepo = Box::new(ErrorRepository::default());
                                        errorRepo.error =
                                            Some(Box::new(Entities::Data::Error::ErrorData::new(
                                                "Error while loading form fields by form id.",
                                                Some(&result.err().unwrap().to_string()),
                                            )));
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
