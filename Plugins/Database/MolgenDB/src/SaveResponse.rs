use function_name::named;
use welds::connections::mssql::MssqlClient;
use Entities::{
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
        _config: &Common::Database::MsSql::Config::Config,
        requestRef: Box<dyn IRequest>,
    ) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("LoadResponse::".to_string() + function_name!())],
        );

        let mut this = SaveResponse::default();
        let requestOption = requestRef
            .as_ref()
            .convert()
            .downcast_ref::<SaveDatabaseRequest>();
        if let Some(request) = requestOption {
            match request.repository {
                KindOfRepoType::RESULTREPO => {
                    let mut repository = Box::new(ResultDataRepository::default());
                    match request.userFunction {
                        KindOfUserFunction::FORMBYPATIENTID => {
                            let result =
                                crate::Transformation::Write::FormUpdater::InsertOrUpdateForm(
                                    &request.queries,
                                    &mut repository,
                                    connector,
                                );
                            if result.is_ok() {
                                this.repository = Some(repository);
                            } else {
                                let mut errorRepo = Box::new(ErrorRepository::default());
                                println!("GKO {:?}", &result.as_ref().err().unwrap().to_string());
                                errorRepo.error =
                                    Some(Box::new(Entities::Data::Error::ErrorData::new(
                                        &result.err().unwrap().to_string(),
                                    )));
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
