/// Imports the `IOperation` and `IResponse` traits from their respective modules within the same parent module.
///
/// These traits are likely used to define domain-specific operations and responses in the interface.
use super::{IOperation::IOperation, IResponse::IResponse};
use std::io::{Error, ErrorKind};

/*
    Interface IDomain
    This interface is used to define the methods that a domain class must implement.
    The apply method is used to apply the domain logic.
*/
pub trait IDomain {
    /*
        This function applies the domain of the plugin
    */
    fn apply(&mut self, _user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        Err(Error::from(ErrorKind::Unsupported).into())
    }

    /*
        This function get the operation interface
    */
    fn getOperation(&mut self) -> Option<Box<dyn IOperation>>;
}
