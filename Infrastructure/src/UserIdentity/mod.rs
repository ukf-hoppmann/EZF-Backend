//! Concrete User composition for the Infrastructure layer.
//!
//! The UseCases crate owns the application contracts and source ports. This module wires those
//! ports to the active database adapters without exposing adapter implementations to UserApi.
mod Adapters;
mod support;

use std::sync::Arc;
use UseCases::UserIdentity::Application::service::UserService;

/// Builds the application-facing PatientManager service from the active infrastructure adapters.
///
/// This is the composition-root boundary: UserApi consumes only `PatientManagerService` and never
/// needs to know which concrete database adapter implements the application ports.
pub fn build_service() -> UserService {
    UserService::new(
        Arc::new(Adapters::Writing::MolgenUserPersistence::MolgenUserPersistence::default())
    )
}
