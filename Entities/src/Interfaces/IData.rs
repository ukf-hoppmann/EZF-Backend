use std::fmt::Debug;

use downcast_rs::{impl_downcast, DowncastSync};

use super::KindOfDataType;

#[typetag::serde(tag = "data")]
pub trait IData: Sync + Send + Debug + DowncastSync {
    fn getType(&self) -> KindOfDataType;

    fn to_box(&self) -> Box<dyn IData>;
}
impl_downcast!(sync IData);
