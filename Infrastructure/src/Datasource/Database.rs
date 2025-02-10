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

        let request = self.getRquest();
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
    fn getRquest(&self) -> &dyn IRequest {
        let request = self.request.as_ref().unwrap();
        request.as_ref()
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
        this.request = Some(request);
        this
    }
}
