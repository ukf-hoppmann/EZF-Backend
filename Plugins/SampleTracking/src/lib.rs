#![allow(non_snake_case)]

use std::any::Any;

use UseCases::{
    declare_plugin,
    Interfaces::{IDomain::IDomain, IDynamic::IDynamic, IPlugin::IPlugin},
};

#[repr(C)]
#[repr(align(1))]
#[derive(Default, Clone)]
pub(crate) struct SampleTracking {
    loaded: bool,
}

impl IDynamic for SampleTracking {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

unsafe impl Send for SampleTracking {}

unsafe impl Sync for SampleTracking {}

impl IPlugin for SampleTracking {
    fn name(&self) -> &'static str {
        "SampleTracking"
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

impl IDomain for SampleTracking {
    fn apply(&mut self) {
        todo!()
    }
}

impl SampleTracking {
    fn new() -> Self {
        Self { loaded: false }
    }
}

pub fn CreatePlugin() -> Box<dyn IPlugin> {
    Box::new(SampleTracking::new())
}

declare_plugin!(CreatePlugin);
