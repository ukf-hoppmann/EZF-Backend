//! Application boundary for persisting a patient.
//!
//! The application layer owns the patient persistence contract and deliberately does not depend
//! on MolgenDB, Welds, or the legacy protocol/repository response format.

use Entities::Data::PatientCore::PatientCore;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PersistPatientRequest {
    pub is_new: bool,
    pub patient: PatientCore,
}

pub(crate) trait PatientPersistenceSource: Send + Sync {
    fn persist_patient(
        &self,
        user_id: &str,
        request: &PersistPatientRequest
    ) -> Result<PatientCore, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PersistPatientError {
    Source(String),
}

impl fmt::Display for PersistPatientError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(error) => formatter.write_str(error),
        }
    }
}

impl std::error::Error for PersistPatientError {}

pub(crate) fn persist_patient_with(
    source: &dyn PatientPersistenceSource,
    user_id: &str,
    request: &PersistPatientRequest
) -> Result<PatientCore, PersistPatientError> {
    source
        .persist_patient(user_id, request)
        .map_err(PersistPatientError::Source)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeSource;

    impl PatientPersistenceSource for FakeSource {
        fn persist_patient(
            &self,
            user_id: &str,
            request: &PersistPatientRequest
        ) -> Result<PatientCore, String> {
            assert_eq!(user_id, "user-1");
            assert!(request.is_new);
            assert_eq!(request.patient.first_name, "Jane");
            Ok(request.patient.clone())
        }
    }

    #[test]
    fn application_service_delegates_to_source() {
        let request = PersistPatientRequest {
            is_new: true,
            patient: PatientCore {
                id: Some("11111111-1111-1111-1111-111111111111".to_owned()),
                first_name: "Jane".to_owned(),
                ..Default::default()
            },
        };

        persist_patient_with(&FakeSource, "user-1", &request)
            .expect("source result should be returned");
    }

    struct FailingSource;

    impl PatientPersistenceSource for FailingSource {
        fn persist_patient(
            &self,
            _user_id: &str,
            _request: &PersistPatientRequest
        ) -> Result<PatientCore, String> {
            Err("database unavailable".to_owned())
        }
    }

    #[test]
    fn source_errors_are_preserved_by_the_application_boundary() {
        let request = PersistPatientRequest {
            is_new: false,
            patient: PatientCore::default(),
        };

        let error = persist_patient_with(&FailingSource, "user-1", &request)
            .expect_err("source failure must not be swallowed");

        assert_eq!(error, PersistPatientError::Source("database unavailable".to_owned()));
    }
}
