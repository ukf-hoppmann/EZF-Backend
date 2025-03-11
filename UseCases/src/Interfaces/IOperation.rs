use crate::Protocol::Builder::Protocol;

use super::{IDataSource::IDataSource, IResponse::IResponse};
use std::io::{Error, ErrorKind};

/*
    This trait is used to define the operations that the plugin will have
*/
pub trait IOperation {
    /*
        This function applies the domain of the plugin
    */
    fn apply(&mut self) -> anyhow::Result<Box<dyn IResponse>> {
        Err(Error::from(ErrorKind::Unsupported).into())
    }

    /*
        This function builds the operation of the plugin
    */
    fn build(&mut self, protocol: &Protocol);

    /*
        This function get the data source interface
    */
    fn getDatasource(&self) -> Option<Box<dyn IDataSource>>;

    fn to_op_box(&self) -> Box<dyn IOperation>;
}
