//! Application boundary for reading the forms assigned to a process template or process value.

use crate::Entities::process::Process;
use serde::{ Deserialize, Serialize };
use std::fmt;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum ProcessFormTarget {
    Template {
        process_id: Uuid,
    },
    ProcessValue {
        process_value_id: Uuid,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct GetProcessFormsRequest {
    pub target: ProcessFormTarget,
    pub include_inactive: bool,
}

pub(crate) trait ProcessFormSource: Send + Sync {
    fn get_process_forms(
        &self,
        user_id: &str,
        request: &GetProcessFormsRequest
    ) -> Result<Option<Process>, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GetProcessFormsError {
    Source(String),
    NotFound(Uuid),
}

impl fmt::Display for GetProcessFormsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(error) => formatter.write_str(error),
            Self::NotFound(id) => write!(formatter, "process '{id}' was not found"),
        }
    }
}

impl std::error::Error for GetProcessFormsError {}

fn target_id(target: ProcessFormTarget) -> Uuid {
    match target {
        ProcessFormTarget::Template { process_id } => process_id,
        ProcessFormTarget::ProcessValue { process_value_id } => process_value_id,
    }
}

pub(crate) fn get_process_forms_with(
    source: &dyn ProcessFormSource,
    user_id: &str,
    request: &GetProcessFormsRequest
) -> Result<Process, GetProcessFormsError> {
    source
        .get_process_forms(user_id, request)
        .map_err(GetProcessFormsError::Source)?
        .ok_or_else(|| GetProcessFormsError::NotFound(target_id(request.target)))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeSource {
        process: Option<Process>,
    }

    impl ProcessFormSource for FakeSource {
        fn get_process_forms(
            &self,
            user_id: &str,
            request: &GetProcessFormsRequest
        ) -> Result<Option<Process>, String> {
            assert_eq!(user_id, "user-1");
            assert!(matches!(request.target, ProcessFormTarget::Template { .. }));
            Ok(self.process.clone())
        }
    }

    fn request() -> GetProcessFormsRequest {
        GetProcessFormsRequest {
            target: ProcessFormTarget::Template {
                process_id: "11111111-1111-1111-1111-111111111111".parse().unwrap(),
            },
            include_inactive: true,
        }
    }

    #[test]
    fn application_service_returns_the_process() {
        let result = get_process_forms_with(
            &(FakeSource {
                process: Some(Process {
                    process_name: "Example".to_owned(),
                    ..Default::default()
                }),
            }),
            "user-1",
            &request()
        ).expect("process should be returned");

        assert_eq!(result.process_name, "Example");
    }

    #[test]
    fn missing_process_is_reported_as_not_found() {
        let error = get_process_forms_with(
            &(FakeSource { process: None }),
            "user-1",
            &request()
        ).expect_err("missing process must fail");

        assert!(matches!(error, GetProcessFormsError::NotFound(_)));
    }
}
