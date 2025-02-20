use diesel::MysqlConnection;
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
        connectionResult: &anyhow::Result<&'static MysqlConnection, String>,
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
                    // TODO gko implement the data access here ...
                    let repository = Box::new(CoreDataRepository::default());
                    this.repository = Some(repository);
                }
                KindOfRepoType::TESTREPO => {
                    // for testing only
                    let result = connectionResult.is_ok();

                    let repository: Option<Box<dyn IDataRepository>>;

                    if result {
                        repository = Some(Box::new(TestRepository::default()));
                    } else {
                        let err = connectionResult.as_ref().err().unwrap().to_string();
                        repository = Some(Box::new(ErrorRepository::new(&err)));
                    }

                    this.repository = repository;
                }

                _ => unimplemented!(),
            }
        }

        this
    }
}
