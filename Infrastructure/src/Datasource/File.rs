/// Represents the response returned after attempting to load a file.
///
/// This struct is typically used to encapsulate the result of file loading operations,
/// including any relevant metadata, status, or error information.
///
/// # Examples
///
/// ```
/// // Example usage:
/// let response = LoadFileResponse { /* fields */ };
/// ```
use crate::Responses::{LoadFileResponse::LoadFileResponse, SaveFileResponse::SaveFileResponse};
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

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for File {}
unsafe impl Sync for File {}

impl Clone for File {
    fn clone(&self) -> Self {
        let mut clonedRequest = None;
        if self.request.is_some() {
            clonedRequest = Some(self.request.as_ref().unwrap().to_box());
        }
        Self {
            request: clonedRequest,
        }
    }
}

impl IDataSource for File {
    /*
     * This function is used to apply the domain
     */
    #[named]
    fn apply(&mut self, _: &str) -> anyhow::Result<Box<dyn IResponse>> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("File::".to_string() + function_name!())],
        );

        let request = self.getRequest();
        let op = request.getOperation();
        match op {
            KindOfOperation::Load => {
                let response = LoadFileResponse::build(request.to_box());
                return Ok(Box::new(response));
            }
            KindOfOperation::Save => {
                let response = SaveFileResponse::build(request.to_box());
                return Ok(Box::new(response));
            }
            _ => unimplemented!(),
        }
    }

    /*
     * This function is used to get the request
     */
    fn getRequest(&self) -> &dyn IRequest {
        let request = self.request.as_ref().unwrap();
        request.as_ref()
    }

    /*
        Packed that in a boxed trait
    */
    fn to_src_box(&self) -> Box<dyn IDataSource> {
        let this = self.clone();
        Box::new(this)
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
