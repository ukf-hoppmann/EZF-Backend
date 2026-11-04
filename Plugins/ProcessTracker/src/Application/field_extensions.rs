//! Application boundary for loading dynamic extensions of one form field.

use crate::Entities::field_extensions::FieldExtensions;
use serde::{ Deserialize, Serialize };
use std::fmt;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct GetFieldExtensionRequest {
    pub form_id: Uuid,
    pub field_id: Uuid,
    pub option_names: Vec<String>,
    pub form_value_id: Option<Uuid>,
}

impl GetFieldExtensionRequest {
    pub(crate) fn requests_unique_values(&self) -> bool {
        self.option_names.iter().any(|name| name.eq_ignore_ascii_case("unique_fieldvalue"))
    }
}

pub(crate) trait FieldExtensionSource: Send + Sync {
    fn get_field_extension(
        &self,
        user_id: &str,
        request: &GetFieldExtensionRequest
    ) -> Result<Option<FieldExtensions>, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GetFieldExtensionError {
    Source(String),
    NotFound(Uuid),
}

impl fmt::Display for GetFieldExtensionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(error) => formatter.write_str(error),
            Self::NotFound(field_id) => {
                write!(formatter, "no extensions found for field '{field_id}'")
            }
        }
    }
}

impl std::error::Error for GetFieldExtensionError {}

pub(crate) fn get_field_extension_with(
    source: &dyn FieldExtensionSource,
    user_id: &str,
    request: &GetFieldExtensionRequest
) -> Result<FieldExtensions, GetFieldExtensionError> {
    source
        .get_field_extension(user_id, request)
        .map_err(GetFieldExtensionError::Source)?
        .ok_or(GetFieldExtensionError::NotFound(request.field_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeSource;

    impl FieldExtensionSource for FakeSource {
        fn get_field_extension(
            &self,
            user_id: &str,
            request: &GetFieldExtensionRequest
        ) -> Result<Option<FieldExtensions>, String> {
            assert_eq!(user_id, "user-1");
            assert!(request.requests_unique_values());
            Ok(
                Some(FieldExtensions {
                    unique_field_values: Some(vec![serde_json::json!("A")]),
                })
            )
        }
    }

    fn request() -> GetFieldExtensionRequest {
        GetFieldExtensionRequest {
            form_id: "11111111-1111-1111-1111-111111111111".parse().unwrap(),
            field_id: "22222222-2222-2222-2222-222222222222".parse().unwrap(),
            option_names: vec!["other".to_owned(), "unique_fieldvalue".to_owned()],
            form_value_id: None,
        }
    }

    #[test]
    fn service_returns_extensions() {
        let result = get_field_extension_with(&FakeSource, "user-1", &request()).expect(
            "extensions should be returned"
        );

        assert_eq!(result.unique_field_values, Some(vec![serde_json::json!("A")]));
    }

    #[test]
    fn option_matching_is_case_insensitive() {
        let mut request = request();
        request.option_names = vec!["UNIQUE_FIELDVALUE".to_owned()];

        assert!(request.requests_unique_values());
    }
}
