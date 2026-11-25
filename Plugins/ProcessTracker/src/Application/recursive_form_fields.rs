//! Application boundary for reading a recursive form instance.

use crate::Entities::form::Form;
use serde::{ Deserialize, Serialize };
use std::fmt;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct GetRecursiveFormFieldsRequest {
    pub process_value_id: Uuid,
    pub form_id: Uuid,
    pub parent_form_value_id: Uuid,
    pub child_form_value_id: Option<Uuid>,
}

pub(crate) trait RecursiveFormFieldSource: Send + Sync {
    fn get_recursive_form_fields(
        &self,
        user_id: &str,
        request: &GetRecursiveFormFieldsRequest
    ) -> Result<Option<Form>, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GetRecursiveFormFieldsError {
    Source(String),
    NotFound(Uuid),
}

impl fmt::Display for GetRecursiveFormFieldsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(error) => formatter.write_str(error),
            Self::NotFound(form_id) => write!(formatter, "form '{form_id}' was not found"),
        }
    }
}

impl std::error::Error for GetRecursiveFormFieldsError {}

pub(crate) fn get_recursive_form_fields_with(
    source: &dyn RecursiveFormFieldSource,
    user_id: &str,
    request: &GetRecursiveFormFieldsRequest
) -> Result<Vec<Form>, GetRecursiveFormFieldsError> {
    let form = source
        .get_recursive_form_fields(user_id, request)
        .map_err(GetRecursiveFormFieldsError::Source)?
        .ok_or(GetRecursiveFormFieldsError::NotFound(request.form_id))?;

    // The legacy repository serialized one matching form as a one-element list.
    Ok(vec![form])
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeSource {
        form: Option<Form>,
    }

    impl RecursiveFormFieldSource for FakeSource {
        fn get_recursive_form_fields(
            &self,
            user_id: &str,
            request: &GetRecursiveFormFieldsRequest
        ) -> Result<Option<Form>, String> {
            assert_eq!(user_id, "user-1");
            assert_eq!(
                request.parent_form_value_id.to_string(),
                "33333333-3333-3333-3333-333333333333"
            );
            Ok(self.form.clone())
        }
    }

    fn request() -> GetRecursiveFormFieldsRequest {
        GetRecursiveFormFieldsRequest {
            process_value_id: "11111111-1111-1111-1111-111111111111".parse().unwrap(),
            form_id: "22222222-2222-2222-2222-222222222222".parse().unwrap(),
            parent_form_value_id: "33333333-3333-3333-3333-333333333333".parse().unwrap(),
            child_form_value_id: None,
        }
    }

    #[test]
    fn service_preserves_the_legacy_one_element_list() {
        let result = get_recursive_form_fields_with(
            &(FakeSource {
                form: Some(Form {
                    form_name: "Child".to_owned(),
                    ..Default::default()
                }),
            }),
            "user-1",
            &request()
        ).expect("form should be returned");

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].form_name, "Child");
    }

    #[test]
    fn missing_form_is_reported() {
        let error = get_recursive_form_fields_with(
            &(FakeSource { form: None }),
            "user-1",
            &request()
        ).expect_err("missing form must fail");

        assert!(matches!(error, GetRecursiveFormFieldsError::NotFound(_)));
    }
}
