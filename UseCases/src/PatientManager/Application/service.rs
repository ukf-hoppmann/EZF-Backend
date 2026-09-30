//! Composed PatientManager application service.
//!
//! This type is the runtime application boundary consumed by API/host layers. It owns only
//! application ports; concrete database adapters are supplied by the composition root.

use std::sync::Arc;

use Entities::Data::{PatientCore::PatientCore, UserCore::UserCore};

use super::{
    patient_list::{get_patient_list_with, GetPatientListError, GetPatientListRequest, PatientListSource},
    patient_row_count::{get_patient_row_count_with, GetPatientRowCountError, GetPatientRowCountRequest, PatientRowCountSource},
    persist_patient::{persist_patient_with, PersistPatientError, PersistPatientRequest, PatientPersistenceSource},
    persist_user::{persist_user_with, PersistUserError, PersistUserRequest, UserPersistenceSource},
};

#[derive(Clone)]
pub struct PatientManagerService {
    patient_list_source: Arc<dyn PatientListSource>,
    patient_row_count_source: Arc<dyn PatientRowCountSource>,
    patient_persistence_source: Arc<dyn PatientPersistenceSource>,
    user_persistence_source: Arc<dyn UserPersistenceSource>,
}

impl PatientManagerService {
    pub fn new(
        patient_list_source: Arc<dyn PatientListSource>,
        patient_row_count_source: Arc<dyn PatientRowCountSource>,
        patient_persistence_source: Arc<dyn PatientPersistenceSource>,
        user_persistence_source: Arc<dyn UserPersistenceSource>,
    ) -> Self {
        Self {
            patient_list_source,
            patient_row_count_source,
            patient_persistence_source,
            user_persistence_source,
        }
    }

    pub fn get_patient_list(
        &self,
        user_id: &str,
        filter_uri: Option<&str>,
    ) -> Result<Vec<PatientCore>, GetPatientListError> {
        let request = GetPatientListRequest {
            filter_uri: filter_uri.unwrap_or_default().to_owned(),
        };
        get_patient_list_with(self.patient_list_source.as_ref(), user_id, &request)
    }

    pub fn get_patient_row_count(
        &self,
        user_id: &str,
        filter_uri: Option<&str>,
    ) -> Result<u32, GetPatientRowCountError> {
        let request = GetPatientRowCountRequest {
            filter_uri: filter_uri.unwrap_or_default().to_owned(),
        };
        get_patient_row_count_with(self.patient_row_count_source.as_ref(), user_id, &request)
    }

    pub fn persist_patient(
        &self,
        user_id: &str,
        is_new: bool,
        patient: PatientCore,
    ) -> Result<PatientCore, PersistPatientError> {
        let request = PersistPatientRequest { is_new, patient };
        persist_patient_with(self.patient_persistence_source.as_ref(), user_id, &request)
    }

    pub fn persist_user(
        &self,
        authenticated_user: &str,
        is_system_user: bool,
        system_user: &str,
        user: UserCore,
    ) -> Result<(), PersistUserError> {
        let request = PersistUserRequest {
            is_system_user,
            system_user: system_user.to_owned(),
            authenticated_user: authenticated_user.to_owned(),
            user,
        };
        persist_user_with(self.user_persistence_source.as_ref(), &request)
    }
}
