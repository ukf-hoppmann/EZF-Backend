use crate::Interfaces::{IDataRepository::IDataRepository, KindOfRepoType};
use std::any::Any;
use Common::Interfaces::IDynamic::IDynamic;

#[derive(Default)]
pub struct TestRepository {}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for TestRepository {}
unsafe impl Sync for TestRepository {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for TestRepository {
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

impl IDataRepository for TestRepository {
    fn getType(&self) -> KindOfRepoType {
        KindOfRepoType::TESTREPO
    }

    fn to_string(&self) -> Option<String> {
        Some("Database connected but no data read!".to_string())
    }
}
