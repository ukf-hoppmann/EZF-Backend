use super::KindOfDataType;
use downcast_rs::{impl_downcast, DowncastSync};
use serde_json::error;
use std::fmt::Debug;

#[typetag::serde(tag = "data")]
pub trait IData: Sync + Send + Debug + DowncastSync {
    fn getType(&self) -> KindOfDataType;

    fn to_box(&self) -> Box<dyn IData>;

    fn to_json(&self) -> error::Result<String>;
}
impl_downcast!(sync IData);
