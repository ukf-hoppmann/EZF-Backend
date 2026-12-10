use crate::Entities::form::Form;
use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
use serde_json::Value;

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct Field {
    #[serde(rename = "field_id")]
    pub field_id: Option<String>,
    #[serde(rename = "field_name")]
    pub field_name: String,
    #[serde(rename = "field_abbreviation")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_abbreviation: Option<String>,
    #[serde(rename = "field_label")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_label: Option<String>,
    #[serde(rename = "field_type")]
    pub field_type: String,
    #[serde(rename = "field_value")]
    pub field_value: Value,
    #[serde(rename = "field_order")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_order: Option<i32>,
    #[serde(rename = "active")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
    #[serde(rename = "child_form_id")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_child_form_id: Option<String>,
    #[serde(rename = "child_forms")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_child_forms: Option<Vec<Form>>,
    #[serde(rename = "enum_options")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enum_options: Option<Vec<EnumOption>>,
    #[serde(rename = "field_options")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_options: Option<Vec<FieldOption>>,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct EnumOption {
    #[serde(rename = "id")]
    pub id: Option<String>,
    #[serde(rename = "option")]
    pub option: String,
    #[serde(rename = "position")]
    pub position: Option<i32>,
    #[serde(rename = "active")]
    pub active: Option<bool>,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct OptionValues {
    #[serde(rename = "active")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on: Option<Vec<String>>,
    #[serde(rename = "inactive")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub off: Option<Vec<String>>,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct FieldOption {
    #[serde(rename = "id")]
    pub id: Option<String>,
    #[serde(rename = "option")]
    pub option: String,
    #[serde(rename = "value")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<OptionValues>,
    #[serde(rename = "active")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
    #[serde(rename = "attributes")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attributes: Option<Vec<FieldOptionAttribute>>,
}

/// One row from `field_option_attributes`.
///
/// `id` and `active` are optional on input so callers can create attributes
/// without providing database-generated values. Reads always populate both.
#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct FieldOptionAttribute {
    #[serde(rename = "id", skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(rename = "active", skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
    #[serde(rename = "attribute")]
    pub option_attribute: String,
}

#[cfg(test)]
mod tests {
    use super::{ FieldOption, FieldOptionAttribute };
    use serde_json::json;

    #[test]
    fn field_option_omits_attributes_when_not_present() {
        let option = FieldOption {
            id: Some("option-id".to_owned()),
            option: "required_field".to_owned(),
            ..Default::default()
        };

        let serialized = serde_json::to_value(option).expect("FieldOption must serialize");
        assert!(serialized.get("attributes").is_none());
    }

    #[test]
    fn field_option_preserves_an_explicit_empty_attribute_array() {
        let option = FieldOption {
            option: "required_field".to_owned(),
            attributes: Some(Vec::new()),
            ..Default::default()
        };

        let serialized = serde_json::to_value(option).expect("FieldOption must serialize");
        assert_eq!(serialized["attributes"], json!([]));
    }

    #[test]
    fn field_option_round_trips_attribute_objects() {
        let with_attributes =
            json!({
            "id": "option-id",
            "option": "required_field",
            "attributes": [{
                "id": "attribute-id",
                "active": true,
                "attribute": "highlighted"
            }]
        });
        let option: FieldOption = serde_json
            ::from_value(with_attributes.clone())
            .expect("attribute objects must deserialize");
        assert_eq!(
            option.attributes,
            Some(
                vec![FieldOptionAttribute {
                    id: Some("attribute-id".to_owned()),
                    active: Some(true),
                    option_attribute: "highlighted".to_owned(),
                }]
            )
        );
        assert_eq!(serde_json::to_value(option).unwrap(), with_attributes);

        let string_attributes = serde_json::from_value::<FieldOption>(
            json!({
            "id": "option-id",
            "option": "required_field",
            "attributes": ["highlighted"]
        })
        );
        assert!(string_attributes.is_err(), "attribute values must be objects");

        let without_attributes: FieldOption = serde_json
            ::from_value(
                json!({
            "id": "option-id",
            "option": "required_field"
        })
            )
            .expect("FieldOption payloads without attributes must remain valid");
        assert_eq!(without_attributes.attributes, None);

        let null_attributes: FieldOption = serde_json
            ::from_value(
                json!({
            "id": "option-id",
            "option": "required_field",
            "attributes": null
        })
            )
            .expect("null attributes must deserialize as absent");
        assert_eq!(null_attributes.attributes, None);
    }
}
