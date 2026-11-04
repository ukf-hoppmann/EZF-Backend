//! Application boundary for reading one form together with its fields.

use crate::Entities::form::Form;
use serde::{ Deserialize, Serialize };
use std::fmt;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum FormFieldTarget {
    Template {
        process_id: Uuid,
    },
    ProcessValue {
        process_value_id: Uuid,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct GetFormFieldsRequest {
    pub target: FormFieldTarget,
    pub form_id: Uuid,
    pub include_inactive: bool,
}

pub(crate) trait FormFieldSource: Send + Sync {
    fn get_form_fields(
        &self,
        user_id: &str,
        request: &GetFormFieldsRequest
    ) -> Result<Option<Form>, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GetFormFieldsError {
    Source(String),
    NotFound(Uuid),
}

impl fmt::Display for GetFormFieldsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(error) => formatter.write_str(error),
            Self::NotFound(form_id) => write!(formatter, "form '{form_id}' was not found"),
        }
    }
}

impl std::error::Error for GetFormFieldsError {}

pub(crate) fn get_form_fields_with(
    source: &dyn FormFieldSource,
    user_id: &str,
    request: &GetFormFieldsRequest
) -> Result<Form, GetFormFieldsError> {
    source
        .get_form_fields(user_id, request)
        .map_err(GetFormFieldsError::Source)?
        .ok_or(GetFormFieldsError::NotFound(request.form_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeSource {
        form: Option<Form>,
    }

    impl FormFieldSource for FakeSource {
        fn get_form_fields(
            &self,
            user_id: &str,
            request: &GetFormFieldsRequest
        ) -> Result<Option<Form>, String> {
            assert_eq!(user_id, "user-1");
            assert!(matches!(request.target, FormFieldTarget::Template { .. }));
            Ok(self.form.clone())
        }
    }

    fn request() -> GetFormFieldsRequest {
        GetFormFieldsRequest {
            target: FormFieldTarget::Template {
                process_id: "11111111-1111-1111-1111-111111111111".parse().unwrap(),
            },
            form_id: "22222222-2222-2222-2222-222222222222".parse().unwrap(),
            include_inactive: true,
        }
    }

    #[test]
    fn application_service_returns_the_form() {
        let result = get_form_fields_with(
            &(FakeSource {
                form: Some(Form {
                    form_name: "Example".to_owned(),
                    ..Default::default()
                }),
            }),
            "user-1",
            &request()
        ).expect("form should be returned");

        assert_eq!(result.form_name, "Example");
    }

    #[test]
    fn missing_form_is_reported_as_not_found() {
        let error = get_form_fields_with(
            &(FakeSource { form: None }),
            "user-1",
            &request()
        ).expect_err("missing form must fail");

        assert!(matches!(error, GetFormFieldsError::NotFound(_)));
    }
}
