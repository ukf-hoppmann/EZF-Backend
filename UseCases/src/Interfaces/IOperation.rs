use std::io::{Error, ErrorKind};

use super::IResponse::IResponse;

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
}
