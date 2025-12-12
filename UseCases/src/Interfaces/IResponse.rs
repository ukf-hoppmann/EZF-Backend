/// Imports the `impl_downcast` macro and the `DowncastSync` trait from the `downcast_rs` crate.
/// These are used to enable safe downcasting of trait objects that are thread-safe (`Sync`).
use downcast_rs::{impl_downcast, DowncastSync};
use Entities::Interfaces::IDataRepository::IDataRepository;

pub trait IResponse: DowncastSync {
    fn hasRepository(&self) -> bool;
    fn getRepository(&self) -> &dyn IDataRepository;
}

impl_downcast!(sync IResponse);
