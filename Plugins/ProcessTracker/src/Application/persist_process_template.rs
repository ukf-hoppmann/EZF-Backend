use Entities::Data::ProcessCore::Process;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PersistProcessTemplateRequest {
    pub templates: Vec<Process>,
}

pub(crate) trait PersistProcessTemplateSource: Send + Sync {
    fn persist_process_template(
        &self,
        username: &str,
        request: &PersistProcessTemplateRequest
    ) -> Result<(), String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PersistProcessTemplateError {
    Source(String),
}

impl fmt::Display for PersistProcessTemplateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(error) => formatter.write_str(error),
        }
    }
}

impl std::error::Error for PersistProcessTemplateError {}

pub(crate) fn persist_process_template_with(
    source: &dyn PersistProcessTemplateSource,
    username: &str,
    request: &PersistProcessTemplateRequest
) -> Result<(), PersistProcessTemplateError> {
    source
        .persist_process_template(username, request)
        .map_err(PersistProcessTemplateError::Source)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeSource;

    impl PersistProcessTemplateSource for FakeSource {
        fn persist_process_template(
            &self,
            username: &str,
            request: &PersistProcessTemplateRequest
        ) -> Result<(), String> {
            assert_eq!(username, "user-1");
            assert_eq!(request.templates.len(), 1);
            assert_eq!(request.templates[0].process_name, "Example");
            Ok(())
        }
    }

    #[test]
    fn application_service_delegates_to_source() {
        let request = PersistProcessTemplateRequest {
            templates: vec![Process {
                process_name: "Example".to_owned(),
                ..Default::default()
            }],
        };

        persist_process_template_with(&FakeSource, "user-1", &request).expect(
            "source result should be returned"
        );
    }
}
