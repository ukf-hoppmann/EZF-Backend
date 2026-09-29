#![allow(non_snake_case)]

//! Minimal `Panels` plugin entry point.
//!
//! `Panels` currently exposes only the framework-neutral plugin lifecycle.
//! The former compatibility shell has no productive
//! caller and is intentionally no longer part of the plugin state.

use std::any::Any;
use Common::Interfaces::IDynamic::IDynamic;
use UseCases::{
    declare_plugin,
    Interfaces::{IPlugin::IPlugin},
    Plugin::ApiContract::{PluginKind, PluginManifest},
};

#[repr(C)]
#[repr(align(1))]
#[derive(Default, Clone)]
pub(crate) struct Panels {
    loaded: bool,
}

unsafe impl Send for Panels {}
unsafe impl Sync for Panels {}

impl IDynamic for Panels {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl IPlugin for Panels {
    fn to_box(&self) -> Box<dyn IPlugin> {
        Box::new(self.clone())
    }

    fn name(&self) -> String {
        "Panels".to_string()
    }

    fn manifest(&self) -> PluginManifest {
        PluginManifest::new(self.name(), env!("CARGO_PKG_VERSION"), PluginKind::Domain)
    }

    fn on_load(&mut self) -> bool {
        self.loaded = true;
        self.loaded
    }

    fn on_unload(&mut self) -> bool {
        self.loaded = false;
        !self.loaded
    }

    fn isLoaded(&self) -> bool {
        self.loaded
    }
}

impl Panels {
    pub(crate) fn new() -> Self {
        Self::default()
    }
}

pub fn CreatePlugin() -> Box<dyn IPlugin> {
    Box::new(Panels::new())
}

declare_plugin!(CreatePlugin);
