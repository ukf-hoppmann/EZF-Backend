/// Imports the `IRequest` and `IResponse` traits from their respective modules in the parent directory.
///
/// These traits are typically used to define the structure of request and response objects
/// for data source interfaces.
use super::{IRequest::IRequest, IResponse::IResponse};
use std::io::{Error, ErrorKind};

/*
    This trait is used to define the data source of the plugin
*/
pub trait IDataSource {
    /*
        This function applies the domain of the plugin
    */
    fn apply(&mut self, _user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        Err(Error::from(ErrorKind::Unsupported).into())
    }

    /*
        This function returns the request of the datasource
    */
    fn getRequest(&self) -> &dyn IRequest;

    /*
        packed this in a boxed trait
    */
    fn to_src_box(&self) -> Box<dyn IDataSource>;
}
