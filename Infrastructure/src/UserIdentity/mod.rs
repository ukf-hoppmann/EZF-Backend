//! Concrete UserIdentity composition for the Infrastructure layer.
//!
//! The application-facing service is constructed with an explicitly injected plugin-host instance.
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
