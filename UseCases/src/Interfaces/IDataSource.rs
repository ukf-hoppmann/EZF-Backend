use std::io::{Error, ErrorKind};

use super::{IRequest::IRequest, IResponse::IResponse};

/*
    This trait is used to define the data source of the plugin
*/
pub trait IDataSource {
    /*
        This function applies the domain of the plugin
    */
    fn apply(&mut self) -> anyhow::Result<Box<dyn IResponse>> {
        Err(Error::from(ErrorKind::Unsupported).into())
    }

    /*
        This function returns the request of the datasource
    */
    fn getRequest(&self) -> &dyn IRequest;

    /*
        This function returns if the datasource is a database
    */
    fn hasQuery(&self) -> bool;

    fn to_src_box(&self) -> Box<dyn IDataSource>;
}
