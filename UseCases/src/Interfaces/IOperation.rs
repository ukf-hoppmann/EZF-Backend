/// Imports the `IDataSource` and `IResponse` traits from their respective modules within the parent directory.
///
/// - `IDataSource`: Provides an interface for data source operations.
/// - `IResponse`: Defines the structure and behavior for response objects.
use super::{IDataSource::IDataSource, IResponse::IResponse};
use std::io::{Error, ErrorKind};

/*
    This trait is used to define the operations that the plugin will have
*/
pub trait IOperation {
    /*
        This function applies the domain of the plugin
    */
    fn apply(&mut self, _user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        Err(Error::from(ErrorKind::Unsupported).into())
    }

    /*
        This function get the data source interface
    */
    fn getDatasource(&self) -> Option<Box<dyn IDataSource>>;

    /*
        Packed the code for operation trait
    */
    fn to_op_box(&self) -> Box<dyn IOperation>;
}
