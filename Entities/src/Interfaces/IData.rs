/// Imports the `KindOfDataType` type from the parent module.
///
/// This allows the current module to use `KindOfDataType` without specifying the full path.
/// Typically, `KindOfDataType` represents an enumeration or struct that categorizes or describes different kinds of data types used within the application.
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
