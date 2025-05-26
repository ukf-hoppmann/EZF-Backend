/// Imports the `KindOfOperation` and `Optionals` types from the `Operation` module in the current crate.
///
/// These types are likely used to specify the kind and optional parameters of an operation within the request interface.
use crate::Operation::{KindOfOperation, Optionals};
use downcast_rs::{impl_downcast, DowncastSync};
use std::fmt::Debug;
use Common::Interfaces::IDynamic::IDynamic;

pub trait IRequest: IDynamic + Sync + Send + Debug + DowncastSync {
    fn getOperation(&self) -> KindOfOperation {
        KindOfOperation::Unknown
    }

    fn getOptionals(&self) -> Option<Optionals> {
        None
    }

    fn to_box(&self) -> Box<dyn IRequest>;
}
impl_downcast!(sync IRequest);
