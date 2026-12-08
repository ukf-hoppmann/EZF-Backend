//! Application boundary for loading the patient rows of a process view.

use crate::Entities::process_view::ViewByPatient;
use serde::{ Deserialize, Serialize };
use std::fmt;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct GetProcessViewRequest {
    pub process_id: Uuid,
    pub filter: Option<serde_json::Value>,
    #[serde(default)]
    pub include_inactives: bool,
}

pub(crate) trait ProcessViewSource: Send + Sync {
    fn get_process_view(
        &self,
        user_id: &str,
        request: &GetProcessViewRequest
    ) -> Result<Vec<ViewByPatient>, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GetProcessViewError {
    Source(String),
}

impl fmt::Display for GetProcessViewError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(error) => formatter.write_str(error),
        }
    }
}

impl std::error::Error for GetProcessViewError {}

pub(crate) fn get_process_view_with(
    source: &dyn ProcessViewSource,
    user_id: &str,
    request: &GetProcessViewRequest
) -> Result<Vec<ViewByPatient>, GetProcessViewError> {
    source.get_process_view(user_id, request).map_err(GetProcessViewError::Source)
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
            assert_eq!(request.process_id.to_string(), "11111111-1111-1111-1111-111111111111");
            assert!(request.include_inactives);
            Ok(vec![ViewByPatient::default()])
        }
    }

    #[test]
    fn service_returns_the_mapped_patient_rows() {
        let result = get_process_view_with(
            &FakeSource,
            "user-1",
            &(GetProcessViewRequest {
                process_id: "11111111-1111-1111-1111-111111111111".parse().unwrap(),
                filter: None,
                include_inactives: true,
            })
        ).expect("view should be returned");

        assert_eq!(result.len(), 1);
    }

    struct EmptySource;

    impl ProcessViewSource for EmptySource {
        fn get_process_view(
            &self,
            _user_id: &str,
            _request: &GetProcessViewRequest
        ) -> Result<Vec<ViewByPatient>, String> {
            Ok(Vec::new())
        }
    }

    #[test]
    fn empty_view_is_a_successful_empty_collection() {
        let rows = get_process_view_with(
            &EmptySource,
            "user-1",
            &(GetProcessViewRequest {
                process_id: "11111111-1111-1111-1111-111111111111".parse().unwrap(),
                filter: None,
                include_inactives: false,
            })
        ).expect("an empty view is a valid collection result");

        assert!(rows.is_empty());
    }
}
