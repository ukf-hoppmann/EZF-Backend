use crate::DataAccess::SqlScripts::GetQueryExpression;
use function_name::named;
use welds::{connections::mssql::MssqlClient, WeldsError};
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
        _config: &Common::Database::MsSql::Config::Config,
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
            match request.userFunction {
                KindOfUserFunction::PATIENTLIST => match request.repository {
                    KindOfRepoType::COREDATAREPO => {
                        if let Some(expression) = GetQueryExpression(&request.queries) {
                            let mut repository = Box::new(CoreDataRepository::default());
                            let result = crate::Transformation::Patientlist::CreatePatientlist(
                                &expression,
                                &mut repository,
                                connector,
                            );
                            if result.is_ok() {
                                this.repository = Some(repository);
                            } else {
                                let mut errorRepo = Box::new(ErrorRepository::default());
                                errorRepo.error =
                                    Some(Box::new(Entities::Data::Error::Error::new(
                                        &result.err().unwrap().to_string(),
                                    )));
                                this.repository = Some(errorRepo);
                            }
                        } else {
                            let mut errorRepo = Box::new(ErrorRepository::default());
                            let err = std::io::Error::from(std::io::ErrorKind::ResourceBusy);
                            errorRepo.error = Some(Box::new(Entities::Data::Error::Error::new(
                                &WeldsError::Other(err.into()).to_string(),
                            )));
                            this.repository = Some(errorRepo);
                        }
                    }

                    _ => unimplemented!(),
                },
                _ => unimplemented!(),
            }
        }

        this
    }
}
