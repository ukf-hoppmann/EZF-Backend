use crate::Entities::field::Field;
use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
use serde_json::Value;

#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct ViewByPatient {
    #[serde(rename = "process_value_id")]
    pub process_value_id: String,
    pub active: bool,
    #[serde(rename = "patient")]
    pub patient: ProcessViewPatient,
    #[serde(rename = "fieldsByForms")]
    pub fieldsByForms: Vec<ViewByForm>,
}

#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct ProcessViewPatient {
    pub id: Option<String>,
    pub first_name: String,
    pub last_name: String,
    pub primary_hospital_id: String,
    pub date_of_birth: Value,
    pub sex: Sex,
    #[serde(skip_deserializing)]
    pub identifiers: Option<Vec<Identifier>>,
}

#[repr(C)]
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub(crate) enum Sex {
    #[default]
    #[serde(rename = "u")]
    Unknown = 0x0,
    #[serde(rename = "m")]
    Male = 0x1,
    #[serde(rename = "f")]
    Female = 0x2,
}

#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct Identifier {
    #[serde(rename = "type")]
    pub identifierType: String,
    #[serde(rename = "value")]
    pub value: Option<String>,
}

#[repr(C)]
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct ViewByForm {
    #[serde(rename = "form_id")]
    pub form_id: String,
    #[serde(rename = "fields")]
    pub fields: Vec<Field>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_row_serializes_process_value_identity_and_active_state() {
        let view = ViewByPatient {
            process_value_id: "11111111-1111-1111-1111-111111111111".to_owned(),
            active: false,
            ..Default::default()
        };

        let json = serde_json::to_value(view).expect("view row should serialize");
        assert_eq!(json["process_value_id"], "11111111-1111-1111-1111-111111111111");
        assert_eq!(json["active"].as_bool(), Some(false));
        assert!(json.get("patient").is_some());
        assert!(json.get("fieldsByForms").is_some());
    }
}
