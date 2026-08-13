use crate::Responses::LoadDatabaseResponse::LoadDatabaseResponse;
use function_name::named;
use UseCases::{
    Interfaces::{ IDataSource::IDataSource, IRequest::IRequest, IResponse::IResponse },
    Operation::KindOfOperation,
};

pub struct Database {
    pub(crate) configfile: String,
    pub(crate) request: Box<dyn IRequest>,
}

impl Clone for Database {
    fn clone(&self) -> Self {
        Self {
            configfile: self.configfile.clone(),
            request: self.request.to_box(),
        }
    }
}

impl IDataSource for Database {
    #[named]
    fn apply(&mut self, _: &str) -> anyhow::Result<Box<dyn IResponse>> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&format!("Database::{}", function_name!())]
        );

        let request = self.getRequest();
        match request.getOperation() {
            KindOfOperation::Load => Ok(Box::new(LoadDatabaseResponse::build(request.to_box()))),
            unsupported => anyhow::bail!("Unsupported database operation: {:?}", unsupported),
        }
    }

    fn getRequest(&self) -> &dyn IRequest {
        self.request.as_ref()
    }

    fn to_src_box(&self) -> Box<dyn IDataSource> {
        Box::new(self.clone())
    }
}

impl Database {
    pub fn new(request: Box<dyn IRequest>) -> Self {
        let configfile = super
            ::get_main_config_path()
            .join(super::PLUGIN_CONFIGFILE)
            .to_string_lossy()
            .into_owned();

        Self { configfile, request }
    }
}
