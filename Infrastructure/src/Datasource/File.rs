use crate::Responses::LoadFileResponse::LoadFileResponse;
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
pub struct File {
    pub(crate) request: Option<Box<dyn IRequest>>,
}

impl IDataSource for File {
    /*
     * This function is used to apply the domain
     */
    #[named]
    fn apply(&mut self) -> anyhow::Result<Box<dyn IResponse>> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("File::".to_string() + function_name!())],
        );

        let request = self.getRquest();
        let op = request.getOperation();
        match op {
            KindOfOperation::Load => {
                let response = LoadFileResponse::build(request);
                return Ok(Box::new(response));
            }
            _ => unimplemented!(),
        }
    }

    /*
     * This function is used to get the request
     */
    fn getRquest(&self) -> &dyn IRequest {
        let request = self.request.as_ref().unwrap();
        request.as_ref()
    }
}

/*
 * This implementation is used to implement the Load struct
 */
impl File {
    /*
     * This function is used to setup the domain
     */
    pub fn new(request: Box<dyn IRequest>) -> Self {
        let mut this = Self::default();
        this.request = Some(request);
        this
    }
}
