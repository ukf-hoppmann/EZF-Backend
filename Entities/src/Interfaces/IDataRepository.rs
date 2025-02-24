use downcast_rs::{impl_downcast, DowncastSync};

use super::KindOfRepoType;

#[typetag::serde(tag = "repository")]
pub trait IDataRepository: Sync + Send + DowncastSync {
    fn getType(&self) -> KindOfRepoType;

    fn to_json(&self) -> Option<String> {
        None
    }
}
impl_downcast!(sync IDataRepository);
