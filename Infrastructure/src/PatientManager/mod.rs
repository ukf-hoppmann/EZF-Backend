//! Concrete PatientManager composition for the Infrastructure layer.
//!
//! The UseCases crate owns the application contracts and source ports. This module wires those
//! ports to the active database adapters without exposing adapter implementations to UserApi.

mod Adapters;
mod support;

use std::sync::Arc;
use UseCases::PatientManager::Application::service::PatientManagerService;

/// Builds the application-facing PatientManager service from the active infrastructure adapters.
///
/// This is the composition-root boundary: UserApi consumes only `PatientManagerService` and never
/// needs to know which concrete database adapter implements the application ports.
pub fn build_service() -> PatientManagerService {
    PatientManagerService::new(
        Arc::new(Adapters::Reading::Molgen::MolgenPatientSource::default()),
        Arc::new(Adapters::Reading::MolgenPatientRowCount::MolgenPatientRowCountSource::default()),
        Arc::new(Adapters::Writing::MolgenPatientPersistence::MolgenPatientPersistence::default()),
        Arc::new(Adapters::Writing::MolgenUserPersistence::MolgenUserPersistence::default())
    )
}
