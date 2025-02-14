use crate::Responses::LoadDatabaseResponse::LoadDatabaseResponse;
use ::function_name::named;
use UseCases::{
    Interfaces::{IDataSource::IDataSource, IRequest::IRequest, IResponse::IResponse},
    Operation::KindOfOperation,
};

/*
 * This file represents the database module
 * This module is used to define the database domain
 */
#[derive(Default)]
pub struct Database {
    pub(crate) configfile: String,
    pub(crate) request: Option<Box<dyn IRequest>>,
}

impl IDataSource for Database {
    /*
        This function applies the domain of the plugin
    */
    #[named]
    fn apply(&mut self) -> anyhow::Result<Box<dyn IResponse>> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("Database::".to_string() + function_name!())],
        );

        let request = self.getRequest();
        let op = request.getOperation();
        match op {
            KindOfOperation::Load => {
                let response = LoadDatabaseResponse::build(request);
                return Ok(Box::new(response));
            }
            _ => unimplemented!(),
        }
    }

    /*
        This function is used to get the request
    */
    fn getRequest(&self) -> &dyn IRequest {
        let request = self.request.as_ref().unwrap();
        request.as_ref()
    }

    /*
     * This function is used to set the request
     */
    fn setRequest(&mut self, request: Box<dyn IRequest>) {
        self.request = Some(request);
    }
}

/*
 * This implementation is used to implement the Load struct
 */
impl Database {
    /*
     * This function is used to setup the domain
     */
    pub fn new(request: Box<dyn IRequest>) -> Self {
        let mut this = Self::default();
        let path = Common::Database::Helper::GetMainConfigPath();
        let absolute_path = path.join("mainconfig".to_string());
        this.configfile = absolute_path.to_str().unwrap().to_string();

        this.request = Some(request);
        this
    }
}
