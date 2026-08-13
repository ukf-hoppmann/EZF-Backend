/// Defines a polymorphic, thread-safe interface for serializable domain data.
///
/// `IData` is intended for heterogeneous collections and dynamic dispatch:
/// - `Sync + Send` allows safe sharing across threads.
/// - `Debug` supports diagnostics/logging.
/// - `DowncastSync` (via `downcast-rs`) enables runtime downcasting from `dyn IData`.
/// - `typetag::serde` enables tagged trait-object serialization/deserialization using the `"data"` tag.
///
/// # Required methods
/// - `get_type`: Returns the concrete [`KindOfDataType`] discriminator.
/// - `to_box`: Produces an owned `Box<dyn IData>` clone-like representation of `self`.
/// - `to_json`: Serializes the value into a JSON `String`, returning a `serde_json` error on failure.
///
/// # Notes
/// `impl_downcast!(sync IData)` provides downcasting helpers for `Box<dyn IData>`,
/// `&dyn IData`, and `&mut dyn IData` in the synchronized (`Sync`) configuration.
use super::KindOfDataType;
use downcast_rs::{ impl_downcast, DowncastSync };
use serde_json::error;
use std::fmt::Debug;

#[typetag::serde(tag = "data")]
pub trait IData: Sync + Send + Debug + DowncastSync {
    fn get_type(&self) -> KindOfDataType;

    fn to_box(&self) -> Box<dyn IData>;

    fn to_json(&self) -> error::Result<String>;
}

impl_downcast!(sync IData);
