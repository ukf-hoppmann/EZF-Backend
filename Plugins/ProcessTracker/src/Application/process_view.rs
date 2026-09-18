//! Application boundary for loading the patient rows of a process view.

use Common::Database::Filter::FilterQuery::FilterRoot;
use Entities::Data::ViewByProcessCore::ViewByPatient;
use serde::{ Deserialize, Serialize };
use std::fmt;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct GetProcessViewRequest {
    pub process_id: Uuid,
    pub filter: Option<FilterRoot>,
}

pub(crate) trait ProcessViewSource: Send + Sync {
    fn get_process_view(
        &self,
        user_id: &str,
        request: &GetProcessViewRequest
    ) -> Result<Vec<ViewByPatient>, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GetProcessViewError(pub String);

impl fmt::Display for GetProcessViewError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for GetProcessViewError {}

pub(crate) fn get_process_view_with(
    source: &dyn ProcessViewSource,
    user_id: &str,
    request: &GetProcessViewRequest
) -> Result<Vec<ViewByPatient>, GetProcessViewError> {
    let patients = source
        .get_process_view(user_id, request)
        .map_err(GetProcessViewError)?;
    if patients.is_empty() {
        return Err(GetProcessViewError(
            "no patients found for the given process and filter".to_owned()
        ));
    }
    Ok(patients)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeSource;

    impl ProcessViewSource for FakeSource {
        fn get_process_view(
            &self,
            user_id: &str,
            request: &GetProcessViewRequest
        ) -> Result<Vec<ViewByPatient>, String> {
            assert_eq!(user_id, "user-1");
            assert_eq!(
                request.process_id.to_string(),
                "11111111-1111-1111-1111-111111111111"
            );
            Ok(vec![ViewByPatient::default()])
        }
    }

    #[test]
    fn service_returns_the_mapped_patient_rows() {
        let result = get_process_view_with(
            &FakeSource,
            "user-1",
            &GetProcessViewRequest {
                process_id: "11111111-1111-1111-1111-111111111111".parse().unwrap(),
                filter: None,
            }
        ).expect("view should be returned");

        assert_eq!(result.len(), 1);
    }
}
