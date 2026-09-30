use DatabaseContracts::{ DatabaseError, DatabaseRequest, DatabaseResponse };
use crate::Plugin::ApiContract::{
    PluginEndpointError,
    PluginEndpointRequest,
    PluginEndpointResponse,
    PluginLifecycleError,
    PluginManifest,
    PluginSessionContext,
};

#[macro_export]
macro_rules! declare_plugin {
    ($constructor:path) => {
        #[unsafe(no_mangle)]
        #[allow(improper_ctypes_definitions)]
        pub unsafe extern "C" fn InstantiateV6(
            host_services: $crate::Plugin::ApiContract::PluginHostServices
        ) -> Box<dyn $crate::Plugin::IPlugin::IPlugin> {
            let _ = $crate::Plugin::ApiContract::initialize_plugin_logging(host_services);
            let constructor: fn() -> Box<dyn $crate::Plugin::IPlugin::IPlugin> = $constructor;
            constructor()
        }
    };
}

pub trait IPlugin: Send + Sync + 'static {
    /// Executes a domain-neutral database request when this plugin exposes database capability.
    fn execute_database(
        &mut self,
        _request: DatabaseRequest
    ) -> Result<DatabaseResponse, DatabaseError> {
        Err(
            DatabaseError::unsupported(
                format!("plugin '{}' does not provide database execution", self.name())
            )
        )
    }

    fn isLoaded(&self) -> bool {
        false
    }

    fn manifest(&self) -> PluginManifest {
        PluginManifest::without_api(self.name())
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

    /// Initializes the plugin with the host capabilities belonging to this plugin instance.
    ///
    /// The default implementation preserves the legacy lifecycle for plugins that do not need
    /// instance-specific host context. Plugins requiring host-provided resources should override
    /// this method instead of consulting process-global state.
    fn on_load_with_host(
        &mut self,
        _host_services: &crate::Plugin::ApiContract::PluginHostServices
    ) -> bool {
        self.on_load()
    }

    fn on_unload(&mut self) -> bool;

    /// Notifies the plugin that a backend session has been discarded.
    ///
    /// The host passes only an opaque session identifier. The default
    /// implementation is a no-op so plugins without session-scoped state do
    /// not need to implement the callback. The callback is invoked under the
    /// plugin-specific runtime lock, not the global plugin-manager lock, so it
    /// may safely call back into `UseCases::Plugin::Factory` for other plugins.
    fn on_session_closed(
        &mut self,
        _context: &PluginSessionContext
    ) -> Result<(), PluginLifecycleError> {
        Ok(())
    }
}
