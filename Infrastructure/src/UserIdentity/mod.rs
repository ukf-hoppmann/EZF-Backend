//! Concrete UserIdentity composition for the Infrastructure layer.
//!
//! The `UseCases::UserIdentity` crate owns the user-persistence contract and source port. This
//! module wires that port to the active database adapter without exposing adapter details to `UserApi`.
mod Adapters;
mod support;

use std::sync::Arc;
use UseCases::UserIdentity::Application::service::UserService;

/// Builds the application-facing UserIdentity service from the active infrastructure adapter.
///
/// This is a composition-root boundary: `UserApi` consumes only `UserService` and does not know
/// which concrete database adapter implements the application port.
pub fn build_service() -> UserService {
    UserService::new(
        Arc::new(Adapters::Writing::MolgenUserPersistence::MolgenUserPersistence::default())
    )
}
