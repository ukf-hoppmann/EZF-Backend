use Entities::Data::FormCore::Form;
use std::fmt;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PersistRecursiveProcessFormRequest {
    pub patient_id: Uuid,
    pub process_value_id: Uuid,
    pub child_form: Form,
}

pub(crate) trait PersistRecursiveProcessFormSource: Send + Sync {
    fn persist_recursive_process_form(
        &self,
        username: &str,
        request: &PersistRecursiveProcessFormRequest
    ) -> Result<(), String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PersistRecursiveProcessFormError {
    Source(String),
}

impl fmt::Display for PersistRecursiveProcessFormError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(error) => formatter.write_str(error),
        }
    }
}

impl std::error::Error for PersistRecursiveProcessFormError {}

pub(crate) fn persist_recursive_process_form_with(
    source: &dyn PersistRecursiveProcessFormSource,
    username: &str,
    request: &PersistRecursiveProcessFormRequest
) -> Result<(), PersistRecursiveProcessFormError> {
    source
        .persist_recursive_process_form(username, request)
        .map_err(PersistRecursiveProcessFormError::Source)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeSource;

    impl PersistRecursiveProcessFormSource for FakeSource {
        fn persist_recursive_process_form(
            &self,
            username: &str,
            request: &PersistRecursiveProcessFormRequest
        ) -> Result<(), String> {
            assert_eq!(username, "user-1");
            assert_eq!(
                request.patient_id,
                "22222222-2222-2222-2222-222222222222".parse::<Uuid>().unwrap()
            );
            assert_eq!(
                request.process_value_id,
                "33333333-3333-3333-3333-333333333333".parse::<Uuid>().unwrap()
            );
            assert_eq!(request.child_form.form_name, "Child form");
            Ok(())
        }
    }

    #[test]
    fn application_service_delegates_to_source() {
        let request = PersistRecursiveProcessFormRequest {
            patient_id: "22222222-2222-2222-2222-222222222222".parse::<Uuid>().unwrap(),
            process_value_id: "33333333-3333-3333-3333-333333333333".parse::<Uuid>().unwrap(),
            child_form: Form {
                form_name: "Child form".to_owned(),
                ..Default::default()
            },
        };

        persist_recursive_process_form_with(&FakeSource, "user-1", &request).expect(
            "source result should be returned"
        );
    }
}
