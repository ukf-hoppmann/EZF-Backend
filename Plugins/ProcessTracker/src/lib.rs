#![allow(non_snake_case)]

use std::{
    any::Any,
    io::{Error, ErrorKind},
};

use function_name::named;
use Common::{
    Helper::Functions::{getCurrentTargetDir, to_static_str},
    Interfaces::IDynamic::IDynamic,
};
use Entities::Interfaces::KindOfDataAccessType;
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
pub(crate) struct ProcessTracker {
    /*
     * This field represents the status of the plugin
     */
    loaded: bool,
    pub(crate) operation: Option<Box<dyn IOperation>>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for ProcessTracker {}
unsafe impl Sync for ProcessTracker {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for ProcessTracker {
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
impl IPlugin for ProcessTracker {
    /*
     * This function returns the name of the plugin
     */
    fn name(&self) -> &'static str {
        "ProcessTracker"
    }

    /*s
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
        if protocol.accesstype == KindOfDataAccessType::QUERIES {
            if !UseCases::Plugin::Factory::FetchPluginByName("MolgenDB").is_some() {
                let plugindir = to_static_str(format!(
                    "{}/Plugins/Database/MolgenDB",
                    getCurrentTargetDir()
                ));
                UseCases::Plugin::Factory::LoadPlugins(plugindir);
            }

            let pluginRef = UseCases::Plugin::Factory::FetchPluginByName("MolgenDB");
            if let Some(plugin) = pluginRef {
                plugin.domainSetup(None, protocol);
            }
        } else {
            let operation = BuildOperation(path, protocol);
            self.operation = Some(operation);
        }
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
impl IDomain for ProcessTracker {
    /*
     * This function is used to apply the domain of the plugin
     */
    #[named]
    fn apply(&mut self) -> anyhow::Result<Box<dyn IResponse>> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("ProcessTracker::".to_string() + function_name!())],
        );

        let pluginRef = UseCases::Plugin::Factory::FetchPluginByName("MolgenDB");
        if let Some(plugin) = pluginRef {
            if let Some(op) = plugin.getDomain().getOperation().as_mut() {
                return op.as_mut().apply();
            }
        } else {
            if self.operation.is_some() {
                return self.operation.as_mut().unwrap().apply();
            }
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
 * This implementation is used to implement the ProcessTracker struct
 */
impl ProcessTracker {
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
    Entities::register_test_logger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);
    Box::new(ProcessTracker::new())
}

/*
 * This macro is used to declare the plugin
 */
declare_plugin!(CreatePlugin);
