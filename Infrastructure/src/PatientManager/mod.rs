//! Concrete PatientManager composition for the Infrastructure layer.
//!
//! The UseCases crate owns the application contracts and source ports. This module wires those
//! ports to the MolgenDB database adapters without exposing the adapter implementation to the
//! application layer or the legacy PatientManager.

mod Adapters;

use anyhow::Result;
use Entities::Data::{ PatientCore::PatientCore, UserCore::UserCore };
use UseCases::PatientManager::Application::{
    patient_list::{ get_patient_list_with, GetPatientListRequest },
    patient_row_count::{ get_patient_row_count_with, GetPatientRowCountRequest },
    persist_patient::{ persist_patient_with, PersistPatientRequest },
    persist_user::{ persist_user_with, PersistUserRequest },
};

/// Reads the patient list through the new PatientManager application/source boundary.
pub fn get_patient_list(user_id: &str, filter_uri: Option<&str>) -> Result<Vec<PatientCore>> {
    let request = GetPatientListRequest {
        filter_uri: filter_uri.unwrap_or_default().to_owned(),
    };
    let source = Adapters::Reading::Molgen::MolgenPatientSource::default();

    get_patient_list_with(&source, user_id, &request).map_err(|error|
        anyhow::anyhow!(error.to_string())
    )
}

/// Reads the visible patient row count through the new PatientManager application/source boundary.
pub fn get_patient_row_count(user_id: &str, filter_uri: Option<&str>) -> Result<u32> {
    let request = GetPatientRowCountRequest {
        filter_uri: filter_uri.unwrap_or_default().to_owned(),
    };
    let source = Adapters::Reading::MolgenPatientRowCount::MolgenPatientRowCountSource::default();

    get_patient_row_count_with(&source, user_id, &request).map_err(|error|
        anyhow::anyhow!(error.to_string())
    )
}

/// Persists a patient through the new PatientManager application/source boundary.
pub fn persist_patient(user_id: &str, is_new: bool, patient: PatientCore) -> Result<PatientCore> {
    let request = PersistPatientRequest { is_new, patient };
    let source = Adapters::Writing::MolgenPatientPersistence::MolgenPatientPersistence::default();

    persist_patient_with(&source, user_id, &request).map_err(|error|
        anyhow::anyhow!(error.to_string())
    )
}

/// Persists a user through the new PatientManager application/source boundary.
pub fn persist_user(
    authenticated_user: &str,
    is_system_user: bool,
    system_user: &str,
    user: UserCore
) -> Result<()> {
    let request = PersistUserRequest {
        is_system_user,
        system_user: system_user.to_owned(),
        authenticated_user: authenticated_user.to_owned(),
        user,
    };
    let source = Adapters::Writing::MolgenUserPersistence::MolgenUserPersistence::default();

    persist_user_with(&source, &request).map_err(|error| anyhow::anyhow!(error.to_string()))
}
