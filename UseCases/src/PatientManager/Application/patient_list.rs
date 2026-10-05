//! Application boundary for reading patients.
//!
//! The application layer owns the patient-domain result and deliberately does not depend on
//! MolgenDB, Welds, or a legacy repository response format.

use crate::PatientManager::Domain::PatientCore::PatientCore;
use FilterContracts::FilterRoot;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetPatientListRequest {
    pub filter: FilterRoot,
}

pub trait PatientListSource: Send + Sync {
    fn get_patient_list(
        &self,
        user_id: &str,
        request: &GetPatientListRequest,
    ) -> Result<Vec<PatientCore>, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GetPatientListError {
    Source(String),
    NotFound,
}

impl fmt::Display for GetPatientListError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(error) => formatter.write_str(error),
            Self::NotFound => formatter.write_str("No patients detected"),
        }
    }
}

impl std::error::Error for GetPatientListError {}

pub fn get_patient_list_with(
    source: &dyn PatientListSource,
    user_id: &str,
    request: &GetPatientListRequest,
) -> Result<Vec<PatientCore>, GetPatientListError> {
    let patients = source
        .get_patient_list(user_id, request)
        .map_err(GetPatientListError::Source)?;

    if patients.is_empty() {
        return Err(GetPatientListError::NotFound);
    }

    Ok(patients)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeSource {
        patients: Vec<PatientCore>,
    }

    impl PatientListSource for FakeSource {
        fn get_patient_list(
            &self,
            user_id: &str,
            request: &GetPatientListRequest,
        ) -> Result<Vec<PatientCore>, String> {
            assert_eq!(user_id, "user-1");
            assert_eq!(request.filter, FilterRoot::default());
            Ok(self.patients.clone())
        }
    }

    fn request() -> GetPatientListRequest {
        GetPatientListRequest {
            filter: FilterRoot::default(),
        }
    }

    #[test]
    fn application_service_returns_source_result() {
        let result = get_patient_list_with(
            &FakeSource {
                patients: vec![PatientCore {
                    id: Some("patient-1".to_owned()),
                    first_name: "Jane".to_owned(),
                    ..Default::default()
                }],
            },
            "user-1",
            &request(),
        )
        .expect("source result should be returned");

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].first_name, "Jane");
    }

    struct FailingSource;

    impl PatientListSource for FailingSource {
        fn get_patient_list(
            &self,
            _user_id: &str,
            _request: &GetPatientListRequest,
        ) -> Result<Vec<PatientCore>, String> {
            Err("database unavailable".to_owned())
        }
    }

    #[test]
    fn source_errors_are_preserved_by_the_application_boundary() {
        let error = get_patient_list_with(
            &FailingSource,
            "user-1",
            &request(),
        )
        .expect_err("source failure must not be swallowed");

        assert_eq!(error, GetPatientListError::Source("database unavailable".to_owned()));
    }

    #[test]
    fn empty_result_preserves_not_found_semantics() {
        let error = get_patient_list_with(
            &FakeSource {
                patients: Vec::new(),
            },
            "user-1",
            &request(),
        )
        .expect_err("an empty patient list must be treated as not found");

        assert_eq!(error, GetPatientListError::NotFound);
    }
}
