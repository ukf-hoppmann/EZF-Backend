//! # VariantFilter Plugin
//!
//! The plugin follows the established `ProcessTracker` design:
//!
//! - a small `IPlugin`/`IDomain` shell owns the loaded state and current
//!   request-scoped operation;
//! - `Functions::FunctionFactory` maps configured function names to protocols;
//! - `domainSetup` creates a cloneable `IOperation` through the local operation
//!   builder;
//! - the operation owns the complete business use case.
//!
//! Unlike the database-only ProcessTracker operations, `LoadSnvData` must keep
//! cache reservation, database retrieval, validation, and publication in one
//! local transaction. Its operation therefore delegates to MolgenDB internally
//! instead of exposing the intermediate database protocol to the REST layer.
//!
//! Exactly two functions are visible to the backend configuration:
//!
//! - `LoadSnvData` executes the complete atomic SNV load, including MolgenDB
//!   retrieval, validation, cache attempt handling, and publication.
//! - `GetSnvCache` returns the current cache generation. The same typed cache
//!   operation also supports internal session cleanup without adding a third
//!   configured function.
#![allow(non_snake_case)]

pub mod Application;
pub mod Domain;
pub(crate) mod Functions;
mod Operations;

use Common::Interfaces::IDynamic::IDynamic;
use Entities::Interfaces::KindOfDataAccessType;
use Functions::FunctionFactory;
use Infrastructure::MainSetup::prepareStartup;
use Operations::BuildOperationHandler;
use UseCases::{
    Interfaces::{
        IDomain::IDomain,
        IOperation::IOperation,
        IPlugin::IPlugin,
        IResponse::IResponse,
    },
    Protocol::Builder::Protocol,
    declare_plugin,
};
use function_name::named;
use std::{ any::Any, io::{ Error, ErrorKind } };

#[repr(C)]
#[repr(align(1))]
#[derive(Default)]
pub struct VariantFilter {
    loaded: bool,
    database: String,
    operation: Option<Box<dyn IOperation>>,
}

/// Compatibility alias for integrations that used the original plugin type.
pub type VariantFilterPlugin = VariantFilter;

unsafe impl Send for VariantFilter {}
unsafe impl Sync for VariantFilter {}

impl Clone for VariantFilter {
    fn clone(&self) -> Self {
        Self {
            loaded: self.loaded,
            database: self.database.clone(),
            operation: self.operation.as_ref().map(|operation| operation.to_op_box()),
        }
    }
}

impl IDynamic for VariantFilter {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl IPlugin for VariantFilter {
    fn to_box(&self) -> Box<dyn IPlugin> {
        Box::new(self.clone())
    }

    fn name(&self) -> String {
        "VariantFilter".to_owned()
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
}

impl IDomain for VariantFilter {
    #[named]
    fn apply(&mut self, user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("VariantFilter::".to_string() + function_name!())]
        );

        match self.operation.as_mut() {
            Some(operation) => operation.apply(user),
            None =>
                Err(
                    Error::new(
                        ErrorKind::Other,
                        "VariantFilter domainSetup() was not called"
                    ).into()
                ),
        }
    }

    fn getOperation(&mut self) -> Option<Box<dyn IOperation>> {
        self.operation.as_ref().map(|operation| operation.to_op_box())
    }
}

impl VariantFilter {
    pub(crate) fn new() -> Self {
        Self::default()
    }
}

#[must_use]
pub fn CreatePlugin() -> Box<dyn IPlugin> {
    let _ = prepareStartup();
    Box::new(VariantFilter::new())
}

declare_plugin!(CreatePlugin);
