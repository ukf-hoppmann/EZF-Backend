use Common::Interfaces::IDynamic::IDynamic;

use super::KindOfDataType;

pub trait IData: IDynamic + Sync + Send {
    fn getType(&self) -> KindOfDataType;
}
