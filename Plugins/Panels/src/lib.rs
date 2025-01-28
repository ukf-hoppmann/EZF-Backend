#![allow(non_snake_case)]

use std::any::Any;

use UseCases::{
    declare_plugin,
    Interfaces::{IDomain::IDomain, IDynamic::IDynamic, IPlugin::IPlugin},
};

#[repr(C)]
#[repr(align(1))]
#[derive(Default, Clone)]
pub(crate) struct Panels {
    loaded: bool,
}

impl IDynamic for Panels {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

unsafe impl Send for Panels {}

unsafe impl Sync for Panels {}

impl IPlugin for Panels {
    fn name(&self) -> &'static str {
        "Panels"
    }

    fn on_plugin_load(&mut self) -> bool {
        self.loaded = true;
        self.loaded
    }

    fn on_plugin_unload(&mut self) -> bool {
        self.loaded = false;
        !self.loaded
    }

    fn getDomain(&mut self) -> &mut dyn IDomain {
        self
    }

    fn isLoaded(&self) -> bool {
        self.loaded
    }
}

impl IDomain for Panels {
    fn apply(&mut self) {
        todo!()
    }
}

impl Panels {
    fn new() -> Self {
        Self { loaded: false }
    }
}

pub fn CreatePlugin() -> Box<dyn IPlugin> {
    Box::new(Panels::new())
}

declare_plugin!(CreatePlugin);
