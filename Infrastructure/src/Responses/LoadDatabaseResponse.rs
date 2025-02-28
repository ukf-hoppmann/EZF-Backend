use function_name::named;
use Entities::{
    Interfaces::{IDataRepository::IDataRepository, KindOfRepoType},
    Repositories::{
        CoreDataRepository::CoreDataRepository, ErrorRepository::ErrorRepository,
        TestRepository::TestRepository,
    },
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
pub struct LoadDatabaseResponse {
    /*
     * This field is used to store the repository
     */
    pub(crate) repository: Option<Box<dyn IDataRepository>>,
}

/*
* This implementation is used to implement the Load struct
*/
impl IResponse for LoadDatabaseResponse {
    /*
     * This function is used to get the repository
     */
    fn getRepository(&self) -> &dyn IDataRepository {
        let response = self.repository.as_ref().unwrap();
        response.as_ref()
    }
}

impl LoadDatabaseResponse {
    #[named]
    pub(crate) fn build(request: Box<dyn IRequest>) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("LoadDatabaseResponse::".to_string() + function_name!())],
        );

        let mut this = LoadDatabaseResponse::default();
        let requestRef = request.convert().downcast_ref::<LoadDatabaseRequest>();
        if let Some(request) = requestRef {
            match request.repository {
                KindOfRepoType::COREDATAREPO => {
                    // TODO gko implement the data access here ...
                    let repository = Box::new(CoreDataRepository::default());
                    this.repository = Some(repository);
                }
                KindOfRepoType::TESTREPO => {
                    // for testing only
                    let mut result;
                    let connectionResult =
                        Common::Database::MsSql::ConnectionFactory::establishConnector();
                    result = connectionResult.is_ok();
                    result = result
                        && Common::Database::MsSql::ConnectionFactory::removeConnector().is_ok();

                    let repository: Option<Box<dyn IDataRepository>>;

                    if result {
                        repository = Some(Box::new(TestRepository::default()));
                    } else {
                        repository = Some(Box::new(ErrorRepository::new(
                            &connectionResult.err().unwrap().to_string(),
                        )));
                    }

                    this.repository = repository;
                }

                _ => unimplemented!(),
            }
        }

        this
    }
}
