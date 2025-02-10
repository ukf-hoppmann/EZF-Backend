use std::fmt::Debug;

use Common::Interfaces::IDynamic::IDynamic;

use super::KindOfDataType;

pub trait IData: IDynamic + Sync + Send + Debug {
    fn getType(&self) -> KindOfDataType;
}
