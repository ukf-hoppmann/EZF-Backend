//! Application boundary for counting rows in a process-oriented patient view.

use serde::{ Deserialize, Serialize };
use std::fmt;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct GetViewRowCountRequest {
    pub process_id: Uuid,
    pub filter: Option<serde_json::Value>,
    #[serde(default)]
    pub include_inactives: bool,
}

pub(crate) trait ViewRowCountSource: Send + Sync {
    fn get_view_row_count(
        &self,
        user_id: &str,
        request: &GetViewRowCountRequest
    ) -> Result<u32, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GetViewRowCountError(pub String);

impl fmt::Display for GetViewRowCountError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for GetViewRowCountError {}

pub(crate) fn get_view_row_count_with(
    source: &dyn ViewRowCountSource,
    user_id: &str,
    request: &GetViewRowCountRequest
) -> Result<u32, GetViewRowCountError> {
    source.get_view_row_count(user_id, request).map_err(GetViewRowCountError)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeSource;

    impl ViewRowCountSource for FakeSource {
        fn get_view_row_count(
            &self,
            user_id: &str,
            request: &GetViewRowCountRequest
        ) -> Result<u32, String> {
            assert_eq!(user_id, "user-1");
            assert_eq!(request.process_id.to_string(), "11111111-1111-1111-1111-111111111111");
            assert!(request.include_inactives);
            Ok(7)
        }
    }

    #[test]
    fn service_returns_the_count_from_its_source() {
        let result = get_view_row_count_with(
            &FakeSource,
            "user-1",
            &(GetViewRowCountRequest {
                process_id: "11111111-1111-1111-1111-111111111111".parse().unwrap(),
                filter: None,
                include_inactives: true,
            })
        ).expect("count should be returned");

        assert_eq!(result, 7);
    }
}
