/// Imports the `impl_downcast` macro and the `DowncastSync` trait from the `downcast_rs` crate.
/// These are used to enable downcasting of trait objects that are thread-safe (`Sync`).
use downcast_rs::{impl_downcast, DowncastSync};
use serde_json::error;

use super::KindOfRepoType;

#[typetag::serde(tag = "repository")]
pub trait IDataRepository: Sync + Send + DowncastSync {
    fn getType(&self) -> KindOfRepoType;

    fn to_json(&self, inner: bool) -> error::Result<String>;
}
impl_downcast!(sync IDataRepository);
