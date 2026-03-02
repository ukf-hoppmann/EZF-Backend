/// Represents the response returned after attempting to load a database.
///
/// This struct is typically used to encapsulate the result of a database load operation,
/// including any relevant data or error information.
///
/// # Examples
///
/// ```
/// // Example usage:
/// let response = LoadDatabaseResponse { /* fields */ };
/// ```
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

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for Database {}
unsafe impl Sync for Database {}

impl Clone for Database {
    fn clone(&self) -> Self {
        let mut clonedRequest = None;
        if self.request.is_some() {
            clonedRequest = Some(self.request.as_ref().unwrap().to_box());
        }
        Self {
            configfile: self.configfile.clone(),
            request: clonedRequest,
        }
    }
}

impl IDataSource for Database {
    /*
        This function applies the domain of the plugin
    */
    #[named]
    fn apply(&mut self, _: &str) -> anyhow::Result<Box<dyn IResponse>> {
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
                let response = LoadDatabaseResponse::build(request.to_box());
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
impl Database {
    /*
     * This function is used to setup the domain
     */
    pub fn new(request: Box<dyn IRequest>) -> Self {
        let mut this = Self::default();
        let path = super::GetMainConfigPath();
        let absolute_path = path.join(super::PLUGIN_CONFIGFILE);
        this.configfile = absolute_path.to_str().unwrap().to_string();

        this.request = Some(request);
        this
    }
}
