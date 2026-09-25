//! Application boundary for counting visible patients.
//!
//! The application layer owns the patient-count use case and deliberately does not depend on
//! MolgenDB, Welds, or the legacy repository response format.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GetPatientRowCountRequest {
    pub(crate) filter_uri: String,
}

pub(crate) trait PatientRowCountSource: Send + Sync {
    fn get_patient_row_count(
        &self,
        user_id: &str,
        request: &GetPatientRowCountRequest
    ) -> Result<u32, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GetPatientRowCountError(pub(crate) String);

impl fmt::Display for GetPatientRowCountError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for GetPatientRowCountError {}

pub(crate) fn get_patient_row_count_with(
    source: &dyn PatientRowCountSource,
    user_id: &str,
    request: &GetPatientRowCountRequest
) -> Result<u32, GetPatientRowCountError> {
    source.get_patient_row_count(user_id, request).map_err(GetPatientRowCountError)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeSource;

    impl PatientRowCountSource for FakeSource {
        fn get_patient_row_count(
            &self,
            user_id: &str,
            request: &GetPatientRowCountRequest
        ) -> Result<u32, String> {
            assert_eq!(user_id, "user-1");
            assert_eq!(request.filter_uri, "table=patients");
            Ok(7)
        }
    }

    #[test]
    fn application_service_returns_the_count_from_its_source() {
        let result = get_patient_row_count_with(
            &FakeSource,
            "user-1",
            &(GetPatientRowCountRequest {
                filter_uri: "table=patients".to_owned(),
            })
        ).expect("count should be returned");

        assert_eq!(result, 7);
    }

    struct ZeroSource;

    impl PatientRowCountSource for ZeroSource {
        fn get_patient_row_count(
            &self,
            _user_id: &str,
            _request: &GetPatientRowCountRequest
        ) -> Result<u32, String> {
            Ok(0)
        }
    }

    #[test]
    fn zero_is_a_valid_count() {
        let result = get_patient_row_count_with(
            &ZeroSource,
            "user-1",
            &(GetPatientRowCountRequest {
                filter_uri: "table=patients".to_owned(),
            })
        ).expect("zero is a valid patient count");

        assert_eq!(result, 0);
    }

    struct FailingSource;

    impl PatientRowCountSource for FailingSource {
        fn get_patient_row_count(
            &self,
            _user_id: &str,
            _request: &GetPatientRowCountRequest
        ) -> Result<u32, String> {
            Err("database unavailable".to_owned())
        }
    }

    #[test]
    fn source_errors_are_preserved_by_the_application_boundary() {
        let error = get_patient_row_count_with(
            &FailingSource,
            "user-1",
            &(GetPatientRowCountRequest {
                filter_uri: "table=patients".to_owned(),
            })
        ).expect_err("source failure must not be swallowed");

        assert_eq!(error, GetPatientRowCountError("database unavailable".to_owned()));
    }
}
