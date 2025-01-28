use std::sync::Arc;

use libloading::Library;

use crate::Interfaces::IDomain::IDomain;

pub mod IdFactory;
pub mod PluginManager;

#[derive(Clone)]
pub struct PluginItem {
    pub filename: String,
    pub lib: Option<Arc<Library>>,
    pub plugin: Option<Arc<Box<dyn IDomain>>>,
}

impl PluginItem {
    fn new(filename: &str) -> Self {
        Self {
            lib: None,
            filename: String::from(filename),
            plugin: None,
        }
    }
}
