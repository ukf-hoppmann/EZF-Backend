use Common::Interfaces::IDynamic::IDynamic;

use super::KindOfRepoType;

pub trait IDataRepository: IDynamic + Sync + Send {
    fn getType(&self) -> KindOfRepoType;
    fn to_string(&self) -> Option<String> {
        None
    }
}
