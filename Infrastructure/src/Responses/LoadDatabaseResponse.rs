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

#[repr(C)]
#[derive(Default)]
pub struct LoadDatabaseResponse {
    pub(crate) repository: Option<Box<dyn IDataRepository>>,
}

impl IResponse for LoadDatabaseResponse {
    fn hasRepository(&self) -> bool {
        self.repository.is_some()
    }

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
                    let result = !request.queries.is_empty();
                    let repository: Option<Box<dyn IDataRepository>>;

                    if result {
                        repository = Some(Box::new(TestRepository::default()));
                    } else {
                        repository = Some(Box::new(ErrorRepository::new(
                            "Queries should not be empty",
                            None,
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
