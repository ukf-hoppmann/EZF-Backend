#![allow(non_snake_case)]

use std::{
    any::Any,
    io::{Error, ErrorKind},
};

use Common::Interfaces::IDynamic::IDynamic;
use UseCases::{
    declare_plugin,
    Interfaces::{
        IDomain::IDomain, IOperation::IOperation, IPlugin::IPlugin, IResponse::IResponse,
    },
};

/*
 * This struct represents the plugin
 */
#[repr(C)]
#[repr(align(1))]
#[derive(Default)]
pub(crate) struct SampleTracking {
    /*
     * This field represents the status of the plugin
     */
    loaded: bool,
    pub(crate) operation: Option<Box<dyn IOperation>>,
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
    fn on_load(&mut self) -> bool {
        self.loaded = true;
        self.loaded
    }

    /*
     * This function is called when the plugin is unloaded
     */
    fn on_unload(&mut self) -> bool {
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
     * This function is used to setup the domain
     */
    fn domainSetup(&mut self, operation: Box<dyn IOperation>) {
        self.operation = Some(operation);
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
     * This function is used to apply the domain of the plugin
     */
    fn apply(&mut self) -> anyhow::Result<Box<dyn IResponse>> {
        if self.operation.is_some() {
            return self.operation.as_mut().unwrap().apply();
        }

        Err(Error::from(ErrorKind::Other).into())
    }
}

/*
 * This implementation is used to implement the SampleTracking struct
 */
impl SampleTracking {
    /*
     * This function is used to setup the plugin
     */
    pub(crate) fn new() -> Self {
        Self::default()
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
