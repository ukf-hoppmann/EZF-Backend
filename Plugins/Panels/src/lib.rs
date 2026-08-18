#![allow(non_snake_case)]

/// Domain plugin implementation for `Panels`.
///
/// `Panels` acts as both a plugin entry point and a domain execution target.
/// Once initialized, it stores an [`IOperation`] implementation that is used
/// to handle calls to [`IDomain::apply`].
///
/// Cloning this type preserves the loaded state and creates a boxed clone of
/// the underlying operation when present.

/// Creates a new default `Panels` plugin instance.
///
/// The returned instance starts in an unloaded state and does not contain an
/// operation handler until [`IPlugin::domainSetup`] has been called.

/// Returns this instance as a boxed [`IPlugin`].
///
/// This performs a clone of the current plugin state, including cloning the
/// stored operation when available.

/// Returns the display name of the plugin.
///
/// This name is used when building the plugin manifest and identifying the
/// plugin within the host application.

/// Returns the plugin manifest.
///
/// The manifest includes the plugin name, package version, and declares this
/// plugin as a domain plugin.

/// Loads the plugin and performs startup initialization.
///
/// This method invokes the shared startup preparation routine and stores the
/// resulting loaded state. It returns `true` when initialization succeeds.

/// Unloads the plugin.
///
/// This resets the internal loaded-state flag and returns `true` when the
/// plugin is no longer marked as loaded.

/// Returns the domain interface for this plugin.
///
/// This allows the host to treat the plugin as an [`IDomain`] implementation
/// after it has been loaded.

/// Configures the domain operation for this plugin.
///
/// Builds an operation handler from the provided optional path and protocol,
/// then stores it for later execution by [`IDomain::apply`].

/// Indicates whether the plugin is currently loaded.
///
/// Returns the current internal loaded-state flag.

/// Applies the configured domain operation for the given user.
///
/// This method logs the invocation and forwards execution to the stored
/// operation handler when one has been configured.
///
/// # Errors
///
/// Returns an error if no operation handler has been created yet.

/// Returns a boxed clone of the configured operation, if available.
///
/// This is useful when callers need to inspect or reuse the current operation
/// without taking ownership of the plugin's internal state.

/// Creates the exported plugin instance for dynamic loading.
///
/// This function is the public constructor used by the plugin registration
/// mechanism and returns the plugin as a boxed [`IPlugin`].
use function_name::named;
use std::{ any::Any, io::{ Error, ErrorKind } };
use Common::Interfaces::IDynamic::IDynamic;
use Infrastructure::{ BuildOperationHandler, MainSetup::prepareStartup };
use UseCases::{
    declare_plugin,
    Interfaces::{
        IDomain::IDomain,
        IOperation::IOperation,
        IPlugin::IPlugin,
        IResponse::IResponse,
    },
    Plugin::ApiContract::{ PluginKind, PluginManifest },
    Protocol::Builder::Protocol,
};

#[repr(C)]
#[repr(align(1))]
#[derive(Default)]
pub(crate) struct Panels {
    loaded: bool,
    pub(crate) operation: Option<Box<dyn IOperation>>,
}

unsafe impl Send for Panels {}
unsafe impl Sync for Panels {}

impl Clone for Panels {
    fn clone(&self) -> Self {
        let mut clonedOperation = None;
        if self.operation.is_some() {
            clonedOperation = Some(self.operation.as_ref().unwrap().to_op_box());
        }

        Self {
            loaded: self.loaded,
            operation: clonedOperation,
        }
    }
}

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
        self.loaded = prepareStartup().is_ok();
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
        self.operation = Some(BuildOperationHandler(path, protocol));
    }

    fn isLoaded(&self) -> bool {
        self.loaded
    }
}

impl IDomain for Panels {
    #[named]
    fn apply(&mut self, user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("Panels::".to_string() + function_name!())]
        );

        if self.operation.is_some() {
            return self.operation.as_mut().unwrap().apply(user);
        }

        Err(Error::from(ErrorKind::Other).into())
    }

    fn getOperation(&mut self) -> Option<Box<dyn IOperation>> {
        if let Some(operation) = self.operation.as_ref() {
            return Some(operation.to_op_box());
        }

        None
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
