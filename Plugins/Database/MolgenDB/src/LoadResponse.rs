/// Imports the `named` attribute macro from the `function_name` crate, which allows you to retrieve
/// the name of the current function at runtime. This can be useful for logging, debugging, or
/// tracing purposes by providing contextual information about where code is being executed.
use function_name::named;
use welds::connections::mssql::MssqlClient;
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
                    let mut repository = Box::new(CoreDataRepository::default());
                    match request.userFunction {
                        KindOfUserFunction::PATIENTLIST => {
                            let result =
                                crate::Transformation::Query::Patientlist::CreatePatientlist(
                                    &request.queries,
                                    &mut repository,
                                    connector,
                                );
                            if result.is_ok() {
                                this.repository = Some(repository);
                            } else {
                                let mut errorRepo = Box::new(ErrorRepository::default());
                                errorRepo.error =
                                    Some(Box::new(Entities::Data::Error::ErrorData::new(
                                        &result.err().unwrap().to_string(),
                                    )));
                                this.repository = Some(errorRepo);
                            }
                        }
                        KindOfUserFunction::PROCESSLISTTEMPLATES => {
                            let result =
                                crate::Transformation::Query::ProcessListTemplate::CreateTemplateProcessList(
                                    &mut repository,
                                    connector,
                                );
                            if result.is_ok() {
                                this.repository = Some(repository);
                            } else {
                                let mut errorRepo = Box::new(ErrorRepository::default());
                                let errStr = result.err().unwrap().to_string();
                                errorRepo.error =
                                    Some(Box::new(Entities::Data::Error::ErrorData::new(&errStr)));
                                this.repository = Some(errorRepo);
                            }
                        }
                        KindOfUserFunction::PROCESSLISTBYPATIENTID => {
                            let result =
                                crate::Transformation::Query::ProcessListByPatientId::CreateProcessListByPatientId(
                                    &request.queries,
                                    &mut repository,
                                    connector,
                                );
                            if result.is_ok() {
                                this.repository = Some(repository);
                            } else {
                                let mut errorRepo = Box::new(ErrorRepository::default());
                                let errStr = result.err().unwrap().to_string();
                                errorRepo.error =
                                    Some(Box::new(Entities::Data::Error::ErrorData::new(&errStr)));
                                this.repository = Some(errorRepo);
                            }
                        }
                        KindOfUserFunction::FORMLISTBYPROCESSID => {
                            let result =
                                crate::Transformation::Query::FormListByProcessId::CreateFormlistByProcessId(
                                    &request.queries,
                                    &mut repository,
                                    connector,
                                );
                            if result.is_ok() {
                                this.repository = Some(repository);
                            } else {
                                let mut errorRepo = Box::new(ErrorRepository::default());
                                let errStr = result.err().unwrap().to_string();
                                errorRepo.error =
                                    Some(Box::new(Entities::Data::Error::ErrorData::new(&errStr)));
                                this.repository = Some(errorRepo);
                            }
                        }
                        KindOfUserFunction::FORMFIELDSBYFORMID => {
                            let result =
                                crate::Transformation::Query::FormFieldsByFormId::CreateFormFieldsByFormId(
                                    &request.queries,
                                    &mut repository,
                                    connector,
                                );
                            if result.is_ok() {
                                this.repository = Some(repository);
                            } else {
                                let mut errorRepo = Box::new(ErrorRepository::default());
                                let errStr = result.err().unwrap().to_string();
                                errorRepo.error =
                                    Some(Box::new(Entities::Data::Error::ErrorData::new(&errStr)));
                                this.repository = Some(errorRepo);
                            }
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
