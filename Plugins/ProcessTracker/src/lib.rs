#![allow(non_snake_case)]

//! ProcessTracker plugin entry point and domain implementation.
//!
//! This crate provides a plugin named `ProcessTracker` that can either:
//! - delegate work to another database-backed plugin (when protocol access type is `DATABASE`), or
//! - execute a locally built operation handler.
//!
//! The plugin implements both `IPlugin` and `IDomain`, supports dynamic downcasting via
//! `IDynamic`, and exposes API/manifest endpoint handling through `Api`.
/// Runtime state for the `ProcessTracker` plugin.
///
/// # Fields
/// - `loaded`: Indicates whether the plugin is currently loaded.
/// - `database`: Name of the delegated database plugin (if configured).
/// - `operation`: Locally configured operation handler when not delegating to a database plugin.
///

/// Plugin lifecycle and integration contract implementation.
///
/// Responsibilities include:
/// - lifecycle management (`on_load`, `on_unload`, `isLoaded`)
/// - domain routing (`getDomain`, `domainSetup`)
/// - protocol construction (`buildProtocol`)
/// - plugin metadata and endpoint handling (`manifest`, `handle_endpoint`)
///
/// - If protocol access type is `DATABASE`, parses `protocol.params` as `"<db>|<inner_params>"`,
///   ensures the target plugin is available, and delegates setup to that plugin.
/// - Otherwise, builds and stores a local operation handler.

/// Applies the domain operation for a user.
///
/// Execution order:
/// 1. Try delegated database plugin (if configured and loaded).
/// 2. Fallback to local `operation`.
/// 3. Return a generic I/O error when no executable operation is available.

mod Api;
pub(crate) mod Functions;

use function_name::named;
use std::{ any::Any, io::{ Error, ErrorKind } };
use Common::Interfaces::IDynamic::IDynamic;
use Entities::Interfaces::KindOfDataAccessType;
use Functions::FunctionFactory;
use Infrastructure::{ BuildOperationHandler, MainSetup::prepareStartup };
use UseCases::{
    Interfaces::{
        IDomain::IDomain,
        IOperation::IOperation,
        IPlugin::IPlugin,
        IResponse::IResponse,
    },
    Plugin::ApiContract::{
        PluginEndpointError,
        PluginEndpointRequest,
        PluginEndpointResponse,
        PluginManifest,
    },
    Protocol::Builder::Protocol,
    declare_plugin,
};

#[repr(C)]
#[repr(align(1))]
#[derive(Default)]
pub(crate) struct ProcessTracker {
    loaded: bool,
    database: String,
    pub(crate) operation: Option<Box<dyn IOperation>>,
}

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

impl IDynamic for ProcessTracker {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl IPlugin for ProcessTracker {
    fn to_box(&self) -> Box<dyn IPlugin> {
        Box::new(self.clone())
    }

    fn name(&self) -> String {
        "ProcessTracker".to_string()
    }

    fn on_load(&mut self) -> bool {
        self.loaded = true;
        self.loaded
    }

    fn on_unload(&mut self) -> bool {
        self.loaded = false;
        !self.loaded
    }

    fn getDomain(&mut self) -> &mut dyn IDomain {
        self
    }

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

    fn isLoaded(&self) -> bool {
        self.loaded
    }

    fn buildProtocol(&mut self, function: &str, params: &str) -> Protocol {
        FunctionFactory::CreateProtocol(function, params)
    }

    fn manifest(&self) -> PluginManifest {
        Api::manifest()
    }

    fn handle_endpoint(
        &mut self,
        request: PluginEndpointRequest
    ) -> Result<PluginEndpointResponse, PluginEndpointError> {
        Api::handle(self, request)
    }
}

impl IDomain for ProcessTracker {
    #[named]
    fn apply(&mut self, user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("ProcessTracker::".to_string() + function_name!())]
        );

        let default_err = || Err(Error::from(ErrorKind::Other).into());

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

    fn getOperation(&mut self) -> Option<Box<dyn IOperation>> {
        if let Some(operation) = self.operation.as_ref() {
            return Some(operation.to_op_box());
        }

        None
    }
}

impl ProcessTracker {
    pub(crate) fn new() -> Self {
        Self::default()
    }
}

pub fn CreatePlugin() -> Box<dyn IPlugin> {
    let _ = prepareStartup();
    Box::new(ProcessTracker::new())
}

declare_plugin!(CreatePlugin);
