use crate::Transformation::Write::DBImport::DatasetImporter::Creator;
use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use Entities::Data::{FieldCore::Field, FormCore::Form};

pub(crate) mod DatasetExporter;

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Dataset {
    pub id: String,
    #[serde(rename = "first_name")]
    pub first_name: String,
    #[serde(rename = "last_name")]
    pub last_name: String,
    #[serde(rename = "primary_hospital_id")]
    pub primary_hospital_id: String,
    pub sex: String,
    #[serde(rename = "date_of_birth")]
    pub date_of_birth: String,
    #[serde(rename = "createdBy")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub createdBy: Option<Creator>,
    #[serde(rename = "process")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub process: Option<Process>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Process {
    #[serde(rename = "process_id")]
    pub process_id: Option<String>,
    #[serde(rename = "process_name")]
    pub process_name: String,
    #[serde(rename = "process_value_id")]
    pub process_value_id: String,
    #[serde(rename = "process_active")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub process_active: Option<bool>,
    #[serde(rename = "created_at")]
    pub created_at: NaiveDateTime,
    pub forms: Vec<FormData>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FormData {
    #[serde(rename = "form_id")]
    pub form_id: Option<String>,
    #[serde(rename = "form_name")]
    pub form_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(rename = "form_label")]
    pub form_label: Option<String>,
    #[serde(rename = "parent_form_value_id")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_form_value_id: Option<String>,
    #[serde(rename = "child_form_value_id")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub child_form_value_id: Option<String>,
    #[serde(rename = "form_position")]
    pub form_position: i32,
    #[serde(rename = "form_active")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub form_active: Option<bool>,
    #[serde(rename = "form_fields")]
    pub form_fields: Vec<FormField>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FormField {
    #[serde(rename = "field_id")]
    pub field_id: Option<String>,
    #[serde(rename = "field_name")]
    pub field_name: String,
    #[serde(rename = "field_label")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_label: Option<String>,
    #[serde(rename = "field_type")]
    pub field_type: String,
    #[serde(rename = "field_value")]
    pub field_value: Value,
    #[serde(rename = "field_mandatory")]
    pub field_mandatory: bool,
    #[serde(rename = "field_order")]
    pub field_order: i32,
    #[serde(rename = "field_active")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_active: Option<bool>,
    #[serde(rename = "enum_options")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enum_options: Option<Vec<EnumOption>>,
    #[serde(rename = "field_options")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_options: Option<Vec<FieldOption>>,
    #[serde(rename = "child_forms")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub child_forms: Option<Vec<FormData>>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EnumOption {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub option: String,
    pub position: i32,
    pub active: Option<bool>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FieldOption {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub option: String,
    pub active: Option<bool>,
}

fn CreateMappedChildFieldData(
    isTemplate: bool,
    exportStarted: bool,
    form_fields: &Option<Vec<Field>>,
) -> Vec<FormField> {
    let result = form_fields.as_ref().map(|fields| {
        fields
            .iter()
            .map(|field| {
                let newFieldValue = field.field_value.clone();
                let assignedFieldId = match isTemplate {
                    true => None,
                    false => field.field_id.clone(),
                };
                let formField = FormField {
                    field_id: assignedFieldId,
                    field_name: field.field_name.clone(),
                    field_label: field.field_label.clone(),
                    field_type: field.field_type.clone(),
                    field_value: newFieldValue.clone(),
                    field_mandatory: field.field_mandatory.unwrap(),
                    field_order: field.field_order.unwrap(),
                    field_active: field.active,
                    child_forms: CreateRecursiveMappedChildFormData(
                        isTemplate,
                        exportStarted,
                        &field.child_forms,
                    ),
                    enum_options: field.enum_options.as_ref().map(|options| {
                        options
                            .iter()
                            .map(|opt| {
                                let assignedOptionId = match isTemplate {
                                    true => None,
                                    false => opt.id.clone(),
                                };
                                EnumOption {
                                    id: assignedOptionId,
                                    option: opt.option.clone(),
                                    position: opt.position.unwrap(),
                                    active: opt.active,
                                }
                            })
                            .collect()
                    }),
                    field_options: field.field_options.as_ref().map(|options| {
                        options
                            .iter()
                            .map(|opt| {
                                let assignedOptionId = match isTemplate {
                                    true => None,
                                    false => opt.id.clone(),
                                };
                                FieldOption {
                                    id: assignedOptionId,
                                    option: opt.option.clone(),
                                    active: opt.active,
                                }
                            })
                            .collect()
                    }),
                };
                formField
            })
            .collect()
    });

    result.unwrap_or_default()
}

pub(crate) fn CreateRecursiveMappedChildFormData(
    isTemplate: bool,
    exportStarted: bool,
    child_forms: &Option<Vec<Form>>,
) -> Option<Vec<FormData>> {
    if child_forms.is_none() {
        return None;
    }

    let result = child_forms.as_ref().map(|form| {
        form.iter()
            .map(|f| {
                let assignedFormId = match isTemplate {
                    true => None,
                    false => f.form_id.clone(),
                };

                let childFormValueId = f.child_form_value_id.clone();
                let exportStarted = match exportStarted {
                    true => (false, None),
                    false => (exportStarted, f.parent_form_value_id.clone()),
                    // We only want to set the exportStarted flag for the first level of child forms, which is determined by the parent form's exportStarted value. Once we have processed the first level of child forms, we set exportStarted to false for any further nested child forms. This way, we can ensure that the exportStarted flag is only true for the first level of child forms and not for any deeper nested forms.
                };

                FormData {
                    form_id: assignedFormId,
                    form_name: f.form_name.clone(),
                    form_label: f.form_label.clone(),
                    form_position: f.form_position,
                    form_active: f.active,
                    parent_form_value_id: exportStarted.1,
                    child_form_value_id: childFormValueId,
                    form_fields: CreateMappedChildFieldData(
                        isTemplate,
                        exportStarted.0,
                        &f.form_fields,
                    ),
                }
                // We create a new FormData instance for each child form, mapping the properties from the original Form. The form_id is set to None if we are creating a template, otherwise it retains the original form_id. The parent_form_value_id is set based on the exportStarted flag, ensuring that only the first level of child forms has this value set, while deeper nested forms will have it set to None. The child_form_value_id is retained from the original form. The form_fields are created by calling CreateMappedChildFieldData, which handles the mapping of fields and their nested child forms recursively.
            })
            .collect()
    });
    result
}
