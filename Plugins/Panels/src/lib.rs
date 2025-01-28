#![allow(non_snake_case)]

use std::any::Any;

use UseCases::{
    declare_plugin,
    Interfaces::{IDomain::IDomain, IDynamic::IDynamic, IPlugin::IPlugin},
};

/*
 * This struct represents the plugin
 */
#[repr(C)]
#[repr(align(1))]
#[derive(Default, Clone)]
pub(crate) struct Panels {
    /*
     * This field represents the status of the plugin
     */
    loaded: bool,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for Panels {}
unsafe impl Sync for Panels {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for Panels {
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

/*
 * This implementation is used to implement the IPlugin trait
*/
impl IPlugin for Panels {
    /*
     * This function returns the name of the plugin
     */
    fn name(&self) -> &'static str {
        "Panels"
    }

    /*
     * This function is called when the plugin is loaded
     */
    fn on_plugin_load(&mut self) -> bool {
        self.loaded = true;
        self.loaded
    }

    /*
     * This function is called when the plugin is unloaded
     */
    fn on_plugin_unload(&mut self) -> bool {
        self.loaded = false;
        !self.loaded
    }

    /*
     * This function returns the domain of the plugin
     */
    fn getDomain(&mut self) -> &mut dyn IDomain {
        self
    }

    /*
     * This function returns the status of the plugin
     */
    fn isLoaded(&self) -> bool {
        self.loaded
    }
}

/*
 * This implementation is used to implement the IDomain trait
 */
impl IDomain for Panels {
    /*
     * This function applies the domain of the plugin
     */
    fn apply(&mut self) -> bool {
        self.isLoaded()
    }
}

/*
 * This implementation is used to implement the Panels struct
 */
impl Panels {
    /*
     * This function creates a new instance of the plugin
     */
    fn new() -> Self {
        Self { loaded: false }
    }
}

/*
 * This function creates a new instance of the plugin
 */
pub fn CreatePlugin() -> Box<dyn IPlugin> {
    Box::new(Panels::new())
}

/*
 * This macro is used to declare the plugin
 */
declare_plugin!(CreatePlugin);
