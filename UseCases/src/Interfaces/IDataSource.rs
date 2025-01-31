use std::io::{Error, ErrorKind};

use crate::Operation::Action;

use super::IResponse::IResponse;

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
        This function returns the action of the plugin
    */
    fn getAction(&self) -> Action;
}
