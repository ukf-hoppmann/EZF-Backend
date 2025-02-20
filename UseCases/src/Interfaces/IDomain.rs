use std::io::{Error, ErrorKind};

use super::{IOperation::IOperation, IResponse::IResponse};

/*
    Interface IDomain
    This interface is used to define the methods that a domain class must implement.
    The apply method is used to apply the domain logic.
*/
pub trait IDomain {
    /*
        This function applies the domain of the plugin
    */
    fn apply(&mut self) -> anyhow::Result<Box<dyn IResponse>> {
        Err(Error::from(ErrorKind::Unsupported).into())
    }

    /*
        This function get the operation interface
    */
    fn getOperation(&mut self) -> Option<Box<dyn IOperation>>;
}
