use crate::Interfaces::{IDataRepository::IDataRepository, KindOfRepoType};
use std::any::Any;
use Common::Interfaces::IDynamic::IDynamic;

#[derive(Default)]
pub struct DummyRepository {}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for DummyRepository {}
unsafe impl Sync for DummyRepository {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for DummyRepository {
    /*
     * This function returns the plugin as any
     */
    fn as_any(&self) -> &dyn Any {
        self
    }

    /*
     * This function returns the plugin as mutable any
     */
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl IDataRepository for DummyRepository {
    fn getType(&self) -> KindOfRepoType {
        KindOfRepoType::DummyRepo
    }

    fn to_string(&self) -> Option<String> {
        Some("Not yet Implemented!".to_string())
    }
}
