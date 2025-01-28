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
pub(crate) struct SampleTracking {
    /*
     * This field represents the status of the plugin
     */
    loaded: bool,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for SampleTracking {}
unsafe impl Sync for SampleTracking {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for SampleTracking {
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
impl IPlugin for SampleTracking {
    /*
     * This function returns the name of the plugin
     */
    fn name(&self) -> &'static str {
        "SampleTracking"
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
impl IDomain for SampleTracking {
    /*
     * This function applies the domain of the plugin
     */
    fn apply(&mut self) -> bool {
        self.isLoaded()
    }
}

/*
 * This implementation is used to implement the SampleTracking struct
 */
impl SampleTracking {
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
    Box::new(SampleTracking::new())
}

/*
 * This macro is used to declare the plugin
 */
declare_plugin!(CreatePlugin);
