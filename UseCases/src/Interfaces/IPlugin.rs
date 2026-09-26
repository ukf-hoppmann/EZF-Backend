/// Defines the core contract for a dynamically loadable plugin.
///
/// Implementors are expected to be thread-safe (`Send + Sync`) and have a `'static` lifetime,
/// making them suitable for long-lived runtime/plugin-host integration.
///
/// # Lifecycle
/// A plugin typically follows this lifecycle:
/// 1. Construction by the host.
/// 2. `on_load` initialization.
/// 3. Request handling via `buildProtocol` and/or `handle_endpoint`.
/// 4. Optional session lifecycle notifications via `on_session_closed`.
/// 5. `domainSetup` configuration updates when required.
/// 6. `on_unload` cleanup before shutdown/unload.
///
/// # Notes
/// - Default implementations are provided for selected methods.
/// - Endpoint handling defaults to "not supported".
/// - Protocol building is unimplemented by default and must be overridden when used.
///
/// Returns whether the plugin is currently loaded and operational.
///
/// Default: `false`.
///
/// Returns the plugin manifest describing metadata and optional API surface.
///
/// Default: a manifest without API information, based on `name()`.
///
/// Builds a protocol object for a function call with serialized parameters.
///
/// # Parameters
/// - `function`: Logical function/action name to execute.
/// - `params`: Serialized parameters payload.
///
/// # Panics
/// The default implementation panics via `unimplemented!()`.
/// Override this method if protocol-based invocation is supported.
///
/// Handles a typed endpoint request and returns a typed endpoint response.
///
/// # Errors
/// Default implementation returns `PluginEndpointError::not_supported`
/// for the requested endpoint id.
///
/// Returns the plugin's human-readable unique name/identifier.
///
/// Creates a boxed clone/copy of this plugin as a trait object.
///
/// Useful for host abstractions that need owned polymorphic plugin instances.
///
/// Called when the plugin is being loaded.
///
/// Return `true` on successful initialization, `false` otherwise.
///
/// Called when the plugin is being unloaded.
///
/// Return `true` on successful cleanup, `false` otherwise.
///
/// Returns mutable access to the plugin's domain object.
///
/// The domain is typically used to expose business-specific capabilities
/// to the host/runtime.
///
/// Applies domain-level setup using an optional path and a protocol reference.
///
/// # Parameters
/// - `path`: Optional setup/configuration path.
/// - `protocol`: Protocol context used to initialize/configure the domain.
use super::IDomain::IDomain;
use DatabaseContracts::{DatabaseError, DatabaseRequest, DatabaseResponse};
use crate::{
    Plugin::ApiContract::{
        PluginEndpointError,
        PluginEndpointRequest,
        PluginEndpointResponse,
        PluginLifecycleError,
        PluginManifest,
        PluginSessionContext,
    },
    Protocol::Builder::Protocol,
};

#[macro_export]
macro_rules! declare_plugin {
    ($constructor:path) => {
        #[unsafe(no_mangle)]
        #[allow(improper_ctypes_definitions)]
        pub unsafe extern "C" fn InstantiateV6(
            host_services: $crate::Plugin::ApiContract::PluginHostServices
        ) -> Box<dyn $crate::Interfaces::IPlugin::IPlugin> {
            let _ = $crate::Plugin::ApiContract::initialize_plugin_logging(host_services);
            let constructor: fn() -> Box<dyn $crate::Interfaces::IPlugin::IPlugin> = $constructor;
            constructor()
        }
    };
}

pub trait IPlugin: Send + Sync + 'static {
    /// Executes a domain-neutral database request when this plugin exposes database capability.
    fn execute_database(
        &mut self,
        _request: DatabaseRequest,
    ) -> Result<DatabaseResponse, DatabaseError> {
        Err(DatabaseError::unsupported(format!(
            "plugin '{}' does not provide database execution",
            self.name()
        )))
    }

    fn isLoaded(&self) -> bool {
        false
    }

    fn manifest(&self) -> PluginManifest {
        PluginManifest::without_api(self.name())
    }

    fn buildProtocol(&mut self, _function: &str, _params: &str) -> Protocol {
        unimplemented!()
    }

    fn handle_endpoint(
        &mut self,
        request: PluginEndpointRequest
    ) -> Result<PluginEndpointResponse, PluginEndpointError> {
        Err(PluginEndpointError::not_supported(&request.endpoint_id))
    }

    fn name(&self) -> String;

    fn to_box(&self) -> Box<dyn IPlugin>;

    fn on_load(&mut self) -> bool;

    fn on_unload(&mut self) -> bool;

    /// Notifies the plugin that a backend session has been discarded.
    ///
    /// The host passes only an opaque session identifier. The default
    /// implementation is a no-op so plugins without session-scoped state do
    /// not need to implement the callback. The current factory invokes this
    /// callback while holding its manager lock, so implementations must not
    /// call back into `UseCases::Plugin::Factory`.
    fn on_session_closed(
        &mut self,
        _context: &PluginSessionContext
    ) -> Result<(), PluginLifecycleError> {
        Ok(())
    }

    fn getDomain(&mut self) -> &mut dyn IDomain;

    fn domainSetup(&mut self, path: Option<&str>, protocol: &Protocol);
}
