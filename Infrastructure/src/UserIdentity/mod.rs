//! Concrete UserIdentity composition for the Infrastructure layer.
//!
//! The application-facing service is constructed with an explicit plugin-host instance. The
//! zero-argument builder remains only as a deprecated compatibility adapter for older tests.
mod Adapters;
mod support;

use std::sync::Arc;
use PluginHost::PluginHostInstance::PluginHostInstance;
use UseCases::UserIdentity::Application::service::UserService;

/// Builds the application-facing UserIdentity service using the explicitly owned plugin host.
pub fn build_service_with_host(plugin_host: Arc<PluginHostInstance>) -> UserService {
    UserService::new(
        Arc::new(Adapters::Writing::MolgenUserPersistence::MolgenUserPersistence::new(plugin_host))
    )
}

/// Compatibility builder for older tests/integrations. BackendSrv uses `build_service_with_host`.
#[deprecated(note = "inject Arc<PluginHostInstance> using build_service_with_host")]
pub fn build_service() -> UserService {
    #[allow(deprecated)]
    let plugin_host = PluginHost::Factory::shared_instance();
    build_service_with_host(plugin_host)
}
