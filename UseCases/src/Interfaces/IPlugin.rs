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

    // fn getDomain(&mut self) -> &mut dyn IDomain;

    // fn domainSetup(&mut self, path: Option<&str>, protocol: &Protocol);
}
