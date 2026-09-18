use Entities::Data::ProcessCore::Process;
use serde::{ Deserialize, Serialize };
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ListProcessTemplatesRequest {
    pub include_inactive: bool,
}

pub(crate) trait ProcessTemplateSource: Send + Sync {
    fn list_templates(
        &self,
        user_id: &str,
        request: &ListProcessTemplatesRequest
    ) -> Result<Vec<Process>, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ListProcessTemplatesError {
    Source(String),
}

impl fmt::Display for ListProcessTemplatesError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(error) => formatter.write_str(error),
        }
    }
}

impl std::error::Error for ListProcessTemplatesError {}

pub(crate) fn list_process_templates_with(
    source: &dyn ProcessTemplateSource,
    user_id: &str,
    request: &ListProcessTemplatesRequest
) -> Result<Vec<Process>, ListProcessTemplatesError> {
    source.list_templates(user_id, request).map_err(ListProcessTemplatesError::Source)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeSource;

    impl ProcessTemplateSource for FakeSource {
        fn list_templates(
            &self,
            user_id: &str,
            request: &ListProcessTemplatesRequest
        ) -> Result<Vec<Process>, String> {
            assert_eq!(user_id, "user-1");
            assert!(request.include_inactive);
            Ok(
                vec![Process {
                    process_id: Some("process-1".to_owned()),
                    process_name: "Example".to_owned(),
                    current_step: Some(1),
                    active: Some(false),
                    ..Default::default()
                }]
            )
        }
    }

    #[test]
    fn application_service_returns_source_result() {
        let result = list_process_templates_with(
            &FakeSource,
            "user-1",
            &(ListProcessTemplatesRequest { include_inactive: true })
        ).expect("source result should be returned");

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].process_id.as_deref(), Some("process-1"));
    }
}
