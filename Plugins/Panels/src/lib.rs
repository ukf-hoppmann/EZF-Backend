#![allow(non_snake_case)]

use std::{
    any::Any,
    io::{Error, ErrorKind},
};

use function_name::named;
use Common::Interfaces::IDynamic::IDynamic;
use Infrastructure::BuildOperation;
use UseCases::{
    declare_plugin,
    Interfaces::{
        IDomain::IDomain, IOperation::IOperation, IPlugin::IPlugin, IResponse::IResponse,
    },
    Protocol::Builder::Protocol,
};

/*
 * This struct represents the plugin
 */
#[repr(C)]
#[repr(align(1))]
#[derive(Default)]
pub(crate) struct Panels {
    /*
     * This field represents the status of the plugin
     */
    loaded: bool,
    pub(crate) operation: Option<Box<dyn IOperation>>,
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
    fn domainSetup(&mut self, path: Option<&str>, protocol: &Protocol) {
        self.operation = Some(BuildOperation(path, protocol));
    }

    /*
     * This function returns the status of the plugins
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
     * This function is used to apply the domain of the plugin
     */
    #[named]
    fn apply(&mut self) -> anyhow::Result<Box<dyn IResponse>> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("Panels::".to_string() + function_name!())],
        );

        if self.operation.is_some() {
            return self.operation.as_mut().unwrap().apply();
        }

        Err(Error::from(ErrorKind::Other).into())
    }

    /*
        This function get the operation interface
    */
    fn getOperation(&mut self) -> Option<Box<dyn IOperation>> {
        if let Some(operation) = self.operation.as_ref() {
            return Some(operation.to_op_box());
        }

        None
    }
}

/*
 * This implementation is used to implement the Panels struct
 */
impl Panels {
    /*
     * This function is used to setup the plugin
     */
    pub(crate) fn new() -> Self {
        let mut this = Self::default();
        this.domainSetup();
        this
    }

    /*
     * This function is used to setup the domain
     */
    fn domainSetup(&mut self) {
        // TODO setup internals here ...
        self.operation = None
    }
}

/*
 * This function creates a new instance of the plugin
 */
pub fn CreatePlugin() -> Box<dyn IPlugin> {
    Entities::register_test_logger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);
    Box::new(Panels::new())
}

/*
 * This macro is used to declare the plugin
 */
declare_plugin!(CreatePlugin);
