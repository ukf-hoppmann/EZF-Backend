use Entities::Data::FormCore::Form;
use std::fmt;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PersistProcessFormRequest {
    pub is_new: bool,
    pub process_value_id: Uuid,
    pub patient_id: Uuid,
    pub process_id: Uuid,
    pub process_form: Form,
}

pub(crate) trait PersistProcessFormSource: Send + Sync {
    fn persist_process_form(
        &self,
        username: &str,
        request: &PersistProcessFormRequest
    ) -> Result<(), String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PersistProcessFormError {
    Source(String),
}

impl fmt::Display for PersistProcessFormError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(error) => formatter.write_str(error),
        }
    }
}

impl std::error::Error for PersistProcessFormError {}

pub(crate) fn persist_process_form_with(
    source: &dyn PersistProcessFormSource,
    username: &str,
    request: &PersistProcessFormRequest
) -> Result<(), PersistProcessFormError> {
    source.persist_process_form(username, request).map_err(PersistProcessFormError::Source)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeSource;

    impl PersistProcessFormSource for FakeSource {
        fn persist_process_form(
            &self,
            username: &str,
            request: &PersistProcessFormRequest
        ) -> Result<(), String> {
            assert_eq!(username, "user-1");
            assert!(request.is_new);
            assert_eq!(request.process_form.form_name, "not-real");
            Ok(())
        }
    }

    #[test]
    fn application_service_delegates_to_source() {
        let request = PersistProcessFormRequest {
            is_new: true,
            process_value_id: "11111111-1111-1111-1111-111111111111".parse().unwrap(),
            patient_id: "22222222-2222-2222-2222-222222222222".parse().unwrap(),
            process_id: "33333333-3333-3333-3333-333333333333".parse().unwrap(),
            process_form: Form {
                form_name: "not-real".to_owned(),
                ..Default::default()
            },
        };

        persist_process_form_with(&FakeSource, "user-1", &request).expect(
            "source result should be returned"
        );
    }
}
