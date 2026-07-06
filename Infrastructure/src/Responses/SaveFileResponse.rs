use function_name::named;
use Entities::Interfaces::IDataRepository::IDataRepository;
use UseCases::Interfaces::{ IRequest::IRequest, IResponse::IResponse };

#[repr(C)]
#[derive(Default)]
pub struct SaveFileResponse {
    pub(crate) repository: Option<Box<dyn IDataRepository>>,
}

impl IResponse for SaveFileResponse {
    fn hasRepository(&self) -> bool {
        self.repository.is_some()
    }

    fn getRepository(&self) -> &dyn IDataRepository {
        let response = self.repository.as_ref().unwrap();
        response.as_ref()
    }
}

impl SaveFileResponse {
    #[named]
    pub(crate) fn build(_request: Box<dyn IRequest>) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("SaveFileResponse::".to_string() + function_name!())]
        );

        let this = SaveFileResponse::default();
        this
    }
}
