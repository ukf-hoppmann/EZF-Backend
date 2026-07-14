//! # ProcessTracker Plugin
//!
//! This module defines the `ProcessTracker` plugin, which implements dynamic plugin loading and domain operation handling
//! for the EZF-Backend system. The plugin is designed to be loaded and managed at runtime, supporting database-backed
//! and non-database-backed operation modes.
//!
//! ## Main Components
//!
//! - **ProcessTracker struct**: Represents the plugin instance, tracking its loaded state, associated database, and operation handler.
//! - **Trait Implementations**:
//!   - `IDynamic`: Enables dynamic downcasting of the plugin.
//!   - `IPlugin`: Provides plugin lifecycle management, domain setup, and protocol building.
//!   - `IDomain`: Handles domain-specific logic and delegates operations to the appropriate handler or sub-plugin.
//!
//! ## Key Methods
//!
//! - `on_load` / `on_unload`: Manage the plugin's loaded state.
//! - `domainSetup`: Configures the plugin for database or non-database access, supporting plugin chaining.
//! - `apply`: Executes the main domain logic, delegating to sub-plugins or the internal operation as needed.
//! - `getOperation`: Retrieves the current operation handler, if any.
//! - `buildProtocol`: Constructs a protocol object for function invocation.
//!
//! ## Usage
//!
//! The plugin is instantiated via the `CreatePlugin` function and registered using the `declare_plugin!` macro.
//!
//! ## Safety
//!
//! The `ProcessTracker` struct is marked as `Send` and `Sync` for safe concurrent usage.
//!
//! ## Dependencies
//!
//! Relies on several interfaces and utility modules from the EZF-Backend ecosystem, including dynamic plugin factories,
//! protocol builders, and logging utilities.
#![allow(non_snake_case)]

use function_name::named;
use std::{ any::Any, io::{ Error, ErrorKind } };
use Common::Interfaces::IDynamic::IDynamic;
use Entities::Interfaces::KindOfDataAccessType;
use Functions::FunctionFactory;
use Infrastructure::{ BuildOperationHandler, MainSetup::prepareStartup };
use UseCases::{
    declare_plugin,
    Interfaces::{
        IDomain::IDomain,
        IOperation::IOperation,
        IPlugin::IPlugin,
        IResponse::IResponse,
    },
    Protocol::Builder::Protocol,
};

pub(crate) mod Functions;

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
    database: String,
    pub(crate) operation: Option<Box<dyn IOperation>>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for ProcessTracker {}
unsafe impl Sync for ProcessTracker {}

impl Clone for ProcessTracker {
    fn clone(&self) -> Self {
        let mut clonedOperation = None;
        if self.operation.is_some() {
            clonedOperation = Some(self.operation.as_ref().unwrap().to_op_box());
        }

        Self {
            loaded: self.loaded,
            database: self.database.clone(),
            operation: clonedOperation,
        }
    }
}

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
     * This function returns the plugin as a boxed trait object
     */
    fn to_box(&self) -> Box<dyn IPlugin> {
        Box::new(self.clone())
    }

    /*
     * This function returns the name of the plugin
     */
    fn name(&self) -> String {
        "ProcessTracker".to_string()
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
        if protocol.accesstype == KindOfDataAccessType::DATABASE {
            let paramsRef = protocol.params.split_once('|');
            if let Some(params) = paramsRef {
                self.database = params.0.to_string();

                let plugin_dir = UseCases::GetPluginDatabaseConfigPath(&self.database)
                    .to_string_lossy()
                    .to_string();

                let _ = UseCases::Plugin::Factory
                    ::load_plugin_if_missing(&self.database, &plugin_dir)
                    .is_ok();

                let _ = UseCases::Plugin::Factory::with_plugin_by_name(&self.database, |plugin| {
                    if plugin.isLoaded() {
                        let mut protocol = protocol.clone();
                        protocol.params = params.1.to_string();
                        plugin.domainSetup(None, &protocol);
                    }
                });
            }
        } else {
            let operation = BuildOperationHandler(path, protocol);
            self.operation = Some(operation);
        }
    }

    /*
     * This function returns the status of the plugin
     */
    fn isLoaded(&self) -> bool {
        self.loaded
    }

    /*
     * This function returns the protocol of the plugin
     */
    fn buildProtocol(&mut self, function: &str, params: &str) -> Protocol {
        FunctionFactory::CreateProtocol(function, params)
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
    fn apply(&mut self, user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("ProcessTracker::".to_string() + function_name!())]
        );

        let default_err = || Err(Error::from(ErrorKind::Other).into());

        // if self.database.is_empty() {
        //     return match self.operation.as_mut() {
        //         Some(op) => op.apply(user),
        //         None => default_err(),
        //     };
        // }

        let apply_result = match
            UseCases::Plugin::Factory::with_plugin_by_name(&self.database, |plugin| {
                if !plugin.isLoaded() {
                    return default_err();
                }

                let mut binding = plugin.getDomain().getOperation();
                let Some(_) = binding.as_mut() else {
                    return default_err();
                };

                binding.unwrap().as_mut().apply(user)
            })
        {
            Some(result) => result,
            None =>
                match self.operation.as_mut() {
                    Some(op) => op.apply(user),
                    None => default_err(),
                }
        };

        apply_result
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
    let _ = prepareStartup();
    Box::new(ProcessTracker::new())
}

/*
 * This macro is used to declare the plugin
 */
declare_plugin!(CreatePlugin);
