//! Molgen persistence adapter for the ProcessTracker form-field read.

use crate::{
    Adapters::Reading::Molgen::MolgenProcessSource,
    Application::{
        form_fields::{ FormFieldSource, FormFieldTarget, GetFormFieldsRequest },
        recursive_form_fields::{ GetRecursiveFormFieldsRequest, RecursiveFormFieldSource },
    },
};
use crate::Support::read_sql_asset;
use DatabaseContracts::{
    DatabaseParameter,
    DatabaseRequest,
    DatabaseRow,
    DatabaseType,
    DatabaseValue,
    QueryRequest,
    ResultColumn,
    ResultSet,
};
use crate::Entities::{
    field::{ EnumOption, Field, FieldOption, FieldOptionAttribute, OptionValues },
    form::Form,
};
use rust_embed::RustEmbed;
use serde_json::Value;
use uuid::Uuid;

#[derive(RustEmbed)]
#[folder = "sql/"]
struct SqlAssets;

const CONTEXT_QUERY: &str = "get_form_field_context.sql";
const FIELDS_QUERY: &str = "get_form_fields.sql";
const ENUM_OPTIONS_QUERY: &str = "get_enum_options.sql";
const FIELD_OPTIONS_QUERY: &str = "get_field_options.sql";
const FIELD_VALUE_QUERY: &str = "get_field_value.sql";
const CHILD_FORM_IDS_QUERY: &str = "get_child_form_ids.sql";
const CHILD_FORMS_QUERY: &str = "get_child_forms.sql";
const RECURSIVE_FORM_VALUE_QUERY: &str = "resolve_recursive_form_value.sql";

#[derive(Debug)]
struct FormContext {
    form: Form,
    process_id: Uuid,
    patient_id: Option<Uuid>,
    process_value_id: Option<Uuid>,
    root_form_value_id: Option<Uuid>,
}

fn sql_asset(name: &str) -> Result<String, String> {
    read_sql_asset::<SqlAssets>(name).ok_or_else(||
        format!("ProcessTracker SQL asset '{name}' is missing")
    )
}

fn execute_query(request: QueryRequest, operation: &str) -> Result<ResultSet, String> {
    PluginContracts::ApiContract::execute_database_query(DatabaseRequest::Query(request), operation)
}

fn required_text(row: &DatabaseRow, name: &str) -> Result<String, String> {
    match row.get(name) {
        Some(DatabaseValue::Text(value)) => Ok(value.clone()),
        Some(DatabaseValue::Null(_)) => Err(format!("form-field column '{name}' is NULL")),
        Some(_) => Err(format!("form-field column '{name}' has an unexpected type")),
        None => Err(format!("form-field column '{name}' is missing")),
    }
}

fn required_uuid(row: &DatabaseRow, name: &str) -> Result<Uuid, String> {
    match row.get(name) {
        Some(DatabaseValue::Uuid(value)) => Ok(*value),
        Some(DatabaseValue::Null(_)) => Err(format!("form-field column '{name}' is NULL")),
        Some(_) => Err(format!("form-field column '{name}' has an unexpected type")),
        None => Err(format!("form-field column '{name}' is missing")),
    }
}

fn required_bool(row: &DatabaseRow, name: &str) -> Result<bool, String> {
    match row.get(name) {
        Some(DatabaseValue::Bool(value)) => Ok(*value),
        Some(DatabaseValue::Null(_)) => Err(format!("form-field column '{name}' is NULL")),
        Some(_) => Err(format!("form-field column '{name}' has an unexpected type")),
        None => Err(format!("form-field column '{name}' is missing")),
    }
}

fn required_i32(row: &DatabaseRow, name: &str) -> Result<i32, String> {
    match row.get(name) {
        Some(DatabaseValue::I32(value)) => Ok(*value),
        Some(DatabaseValue::Null(_)) => Err(format!("form-field column '{name}' is NULL")),
        Some(_) => Err(format!("form-field column '{name}' has an unexpected type")),
        None => Err(format!("form-field column '{name}' is missing")),
    }
}

fn parse_option_attributes(
    raw: Option<String>
) -> Result<Option<Vec<FieldOptionAttribute>>, String> {
    raw.map(|json| {
        serde_json
            ::from_str::<Vec<FieldOptionAttribute>>(&json)
            .map_err(|error| format!("field-option attributes contain invalid JSON: {error}"))
    })
        .transpose()
        .map(|attributes| attributes.filter(|values| !values.is_empty()))
}

fn optional_text(row: &DatabaseRow, name: &str) -> Result<Option<String>, String> {
    match row.get(name) {
        Some(DatabaseValue::Text(value)) => Ok(Some(value.clone())),
        Some(DatabaseValue::Null(DatabaseType::Text)) => Ok(None),
        Some(_) => Err(format!("form-field column '{name}' has an unexpected type")),
        None => Err(format!("form-field column '{name}' is missing")),
    }
}

fn optional_uuid(row: &DatabaseRow, name: &str) -> Result<Option<Uuid>, String> {
    match row.get(name) {
        Some(DatabaseValue::Uuid(value)) => Ok(Some(*value)),
        Some(DatabaseValue::Null(DatabaseType::Uuid)) => Ok(None),
        Some(_) => Err(format!("form-field column '{name}' has an unexpected type")),
        None => Err(format!("form-field column '{name}' is missing")),
    }
}

fn optional_datetime(row: &DatabaseRow, name: &str) -> Result<Option<Value>, String> {
    match row.get(name) {
        Some(DatabaseValue::DateTime(value)) => {
            Ok(
                Some(
                    Value::from(value.format(crate::Support::DATABASE_TIMESTAMP_FORMAT).to_string())
                )
            )
        }
        Some(DatabaseValue::Null(DatabaseType::DateTime)) => Ok(None),
        Some(_) => Err(format!("form-field column '{name}' has an unexpected type")),
        None => Err(format!("form-field column '{name}' is missing")),
    }
}

fn load_context(request: &GetFormFieldsRequest) -> Result<Option<FormContext>, String> {
    let (is_template, target_id) = match request.target {
        FormFieldTarget::Template { process_id } => (true, process_id),
        FormFieldTarget::ProcessValue { process_value_id } => (false, process_value_id),
    };
    let result = execute_query(
        QueryRequest {
            statement: sql_asset(CONTEXT_QUERY)?,
            parameters: vec![
                DatabaseParameter::new(DatabaseValue::Bool(is_template)),
                DatabaseParameter::new(DatabaseValue::Uuid(target_id)),
                DatabaseParameter::new(DatabaseValue::Uuid(request.form_id)),
                DatabaseParameter::new(DatabaseValue::Bool(request.include_inactive))
            ],
            columns: vec![
                ResultColumn::new("form_id", DatabaseType::Uuid),
                ResultColumn::new("form_name", DatabaseType::Text),
                ResultColumn::new("form_label", DatabaseType::Text),
                ResultColumn::new("form_position", DatabaseType::I32),
                ResultColumn::new("form_active", DatabaseType::Bool),
                ResultColumn::new("process_id", DatabaseType::Uuid),
                ResultColumn::new("patient_id", DatabaseType::Uuid),
                ResultColumn::new("process_value_id", DatabaseType::Uuid),
                ResultColumn::new("form_value_id", DatabaseType::Uuid),
                ResultColumn::new("exposed_form_value_id", DatabaseType::Uuid),
                ResultColumn::new("initial_created_at", DatabaseType::DateTime)
            ],
        },
        "form-field context"
    )?;
    let Some(row) = result.rows.first() else {
        return Ok(None);
    };

    Ok(
        Some(FormContext {
            form: Form {
                form_id: Some(required_uuid(row, "form_id")?.to_string()),
                form_name: required_text(row, "form_name")?,
                form_label: Some(required_text(row, "form_label")?),
                form_position: required_i32(row, "form_position")?,
                active: Some(required_bool(row, "form_active")?),
                child_form_value_id: optional_uuid(row, "exposed_form_value_id")?.map(|value|
                    value.to_string()
                ),
                initial_created_at: optional_datetime(row, "initial_created_at")?,
                ..Default::default()
            },
            process_id: required_uuid(row, "process_id")?,
            patient_id: optional_uuid(row, "patient_id")?,
            process_value_id: optional_uuid(row, "process_value_id")?,
            root_form_value_id: optional_uuid(row, "form_value_id")?,
        })
    )
}

fn load_fields(request: &GetFormFieldsRequest) -> Result<Vec<Field>, String> {
    let result = execute_query(
        QueryRequest {
            statement: sql_asset(FIELDS_QUERY)?,
            parameters: vec![
                DatabaseParameter::new(DatabaseValue::Bool(request.include_inactive)),
                DatabaseParameter::new(DatabaseValue::Uuid(request.form_id))
            ],
            columns: vec![
                ResultColumn::new("field_id", DatabaseType::Uuid),
                ResultColumn::new("field_name", DatabaseType::Text),
                ResultColumn::new("field_label", DatabaseType::Text),
                ResultColumn::new("field_type", DatabaseType::Text),
                ResultColumn::new("field_order", DatabaseType::I32),
                ResultColumn::new("field_active", DatabaseType::Bool)
            ],
        },
        "form fields"
    )?;

    result.rows
        .iter()
        .map(|row| {
            Ok(Field {
                field_id: Some(required_uuid(row, "field_id")?.to_string()),
                field_name: required_text(row, "field_name")?,
                field_label: Some(required_text(row, "field_label")?),
                field_type: required_text(row, "field_type")?,
                field_order: Some(required_i32(row, "field_order")?),
                active: Some(required_bool(row, "field_active")?),
                ..Default::default()
            })
        })
        .collect()
}

fn load_enum_options(
    request: &GetFormFieldsRequest,
    field_id: Uuid
) -> Result<Option<Vec<EnumOption>>, String> {
    let result = execute_query(
        QueryRequest {
            statement: sql_asset(ENUM_OPTIONS_QUERY)?,
            parameters: vec![
                DatabaseParameter::new(DatabaseValue::Bool(request.include_inactive)),
                DatabaseParameter::new(DatabaseValue::Uuid(field_id)),
                DatabaseParameter::new(DatabaseValue::Uuid(request.form_id))
            ],
            columns: vec![
                ResultColumn::new("option_id", DatabaseType::Uuid),
                ResultColumn::new("option_name", DatabaseType::Text),
                ResultColumn::new("option_position", DatabaseType::I32),
                ResultColumn::new("option_active", DatabaseType::Bool)
            ],
        },
        "enum options"
    )?;
    let options: Result<Vec<_>, String> = result.rows
        .iter()
        .map(|row| {
            Ok(EnumOption {
                id: Some(required_uuid(row, "option_id")?.to_string()),
                option: required_text(row, "option_name")?,
                position: Some(required_i32(row, "option_position")?),
                active: Some(required_bool(row, "option_active")?),
            })
        })
        .collect();
    let options = options?;
    Ok((!options.is_empty()).then_some(options))
}

fn load_field_options(form_id: Uuid, field_id: Uuid) -> Result<Option<Vec<FieldOption>>, String> {
    let result = execute_query(
        QueryRequest {
            statement: sql_asset(FIELD_OPTIONS_QUERY)?,
            parameters: vec![
                DatabaseParameter::new(DatabaseValue::Uuid(field_id)),
                DatabaseParameter::new(DatabaseValue::Uuid(form_id))
            ],
            columns: vec![
                ResultColumn::new("option_id", DatabaseType::Uuid),
                ResultColumn::new("option_name", DatabaseType::Text),
                ResultColumn::new("option_value", DatabaseType::Text),
                ResultColumn::new("option_active", DatabaseType::Bool),
                ResultColumn::new("option_attributes", DatabaseType::Text)
            ],
        },
        "field options"
    )?;
    let options: Result<Vec<_>, String> = result.rows
        .iter()
        .map(|row| {
            let option = required_text(row, "option_name")?;
            let is_child_label = option.eq_ignore_ascii_case("CHILD_FORMVALUE_LABEL");
            let raw_value = optional_text(row, "option_value")?;
            let attributes = parse_option_attributes(optional_text(row, "option_attributes")?)?;
            Ok(FieldOption {
                id: Some(required_uuid(row, "option_id")?.to_string()),
                option,
                value: if is_child_label {
                    raw_value.map(|value| OptionValues {
                        on: Some(value.split(',').map(str::to_owned).collect()),
                        ..Default::default()
                    })
                } else {
                    None
                },
                active: if is_child_label {
                    None
                } else {
                    Some(required_bool(row, "option_active")?)
                },
                attributes,
            })
        })
        .collect();
    let options = options?;
    Ok((!options.is_empty()).then_some(options))
}

fn load_child_form_id(field_id: Uuid) -> Result<Option<String>, String> {
    let result = execute_query(
        QueryRequest {
            statement: sql_asset(CHILD_FORM_IDS_QUERY)?,
            parameters: vec![DatabaseParameter::new(DatabaseValue::Uuid(field_id))],
            columns: vec![ResultColumn::new("form_id", DatabaseType::Uuid)],
        },
        "child-form ID"
    )?;

    result.rows
        .last()
        .map(|row| required_uuid(row, "form_id").map(|value| value.to_string()))
        .transpose()
}

fn optional_bool(row: &DatabaseRow, name: &str) -> Result<Option<bool>, String> {
    match row.get(name) {
        Some(DatabaseValue::Bool(value)) => Ok(Some(*value)),
        Some(DatabaseValue::Null(DatabaseType::Bool)) => Ok(None),
        Some(_) => Err(format!("form-field column '{name}' has an unexpected type")),
        None => Err(format!("form-field column '{name}' is missing")),
    }
}

fn optional_f64(row: &DatabaseRow, name: &str) -> Result<Option<f64>, String> {
    match row.get(name) {
        Some(DatabaseValue::F64(value)) => Ok(Some(*value)),
        Some(DatabaseValue::Null(DatabaseType::F64)) => Ok(None),
        Some(_) => Err(format!("form-field column '{name}' has an unexpected type")),
        None => Err(format!("form-field column '{name}' is missing")),
    }
}

fn optional_datetime_string(
    row: &DatabaseRow,
    name: &str,
    date_only: bool
) -> Result<Option<String>, String> {
    match row.get(name) {
        Some(DatabaseValue::DateTime(value)) =>
            Ok(Some(if date_only { value.date().to_string() } else { value.to_string() })),
        Some(DatabaseValue::Null(DatabaseType::DateTime)) => Ok(None),
        Some(_) => Err(format!("form-field column '{name}' has an unexpected type")),
        None => Err(format!("form-field column '{name}' is missing")),
    }
}

fn load_field_value(
    context: &FormContext,
    form_id: Uuid,
    field_id: Uuid,
    field_type: &str
) -> Result<Value, String> {
    let (Some(patient_id), Some(process_value_id), Some(form_value_id)) = (
        context.patient_id,
        context.process_value_id,
        context.root_form_value_id,
    ) else {
        return Ok(Value::Null);
    };
    let result = execute_query(
        QueryRequest {
            statement: sql_asset(FIELD_VALUE_QUERY)?,
            parameters: vec![
                DatabaseParameter::new(DatabaseValue::Uuid(field_id)),
                DatabaseParameter::new(DatabaseValue::Uuid(patient_id)),
                DatabaseParameter::new(DatabaseValue::Uuid(process_value_id)),
                DatabaseParameter::new(DatabaseValue::Uuid(form_id)),
                DatabaseParameter::new(DatabaseValue::Uuid(form_value_id)),
                DatabaseParameter::new(DatabaseValue::Text(field_type.to_owned()))
            ],
            columns: vec![
                ResultColumn::new("text_value", DatabaseType::Text),
                ResultColumn::new("bool_value", DatabaseType::Bool),
                ResultColumn::new("number_value", DatabaseType::F64),
                ResultColumn::new("datetime_value", DatabaseType::DateTime),
                ResultColumn::new("enum_value", DatabaseType::Uuid)
            ],
        },
        "field value"
    )?;
    let Some(row) = result.rows.first() else {
        return Ok(Value::Null);
    };

    match field_type.to_ascii_uppercase().as_str() {
        "ENUM" =>
            Ok(
                optional_uuid(row, "enum_value")?
                    .map(|value| Value::from(value.to_string()))
                    .unwrap_or(Value::Null)
            ),
        "STR" => Ok(optional_text(row, "text_value")?.map(Value::from).unwrap_or(Value::Null)),
        "BOOL" => Ok(optional_bool(row, "bool_value")?.map(Value::from).unwrap_or(Value::Null)),
        "INTEGER" =>
            Ok(
                optional_f64(row, "number_value")?
                    .map(|value| Value::from(value as i64))
                    .unwrap_or(Value::Null)
            ),
        "FLOAT" => Ok(optional_f64(row, "number_value")?.map(Value::from).unwrap_or(Value::Null)),
        "DATE" =>
            Ok(
                optional_datetime_string(row, "datetime_value", true)?
                    .map(Value::from)
                    .unwrap_or(Value::Null)
            ),
        "DATETIME" =>
            Ok(
                optional_datetime_string(row, "datetime_value", false)?
                    .map(Value::from)
                    .unwrap_or(Value::Null)
            ),
        "FORM" => Ok(Value::Null),
        _ => Err(format!("unsupported field type '{field_type}'")),
    }
}

fn load_child_forms(
    request: &GetFormFieldsRequest,
    context: &FormContext
) -> Result<Option<Vec<Form>>, String> {
    let (Some(patient_id), Some(process_value_id), Some(form_value_id)) = (
        context.patient_id,
        context.process_value_id,
        context.root_form_value_id,
    ) else {
        return Ok(None);
    };
    let result = execute_query(
        QueryRequest {
            statement: sql_asset(CHILD_FORMS_QUERY)?,
            parameters: vec![
                DatabaseParameter::new(DatabaseValue::Uuid(request.form_id)),
                DatabaseParameter::new(DatabaseValue::Uuid(form_value_id)),
                DatabaseParameter::new(DatabaseValue::Uuid(patient_id)),
                DatabaseParameter::new(DatabaseValue::Uuid(process_value_id)),
                DatabaseParameter::new(DatabaseValue::Uuid(context.process_id)),
                DatabaseParameter::new(DatabaseValue::Bool(request.include_inactive))
            ],
            columns: vec![
                ResultColumn::new("form_id", DatabaseType::Uuid),
                ResultColumn::new("form_name", DatabaseType::Text),
                ResultColumn::new("form_label", DatabaseType::Text),
                ResultColumn::new("form_position", DatabaseType::I32),
                ResultColumn::new("form_active", DatabaseType::Bool),
                ResultColumn::new("parent_form_value_id", DatabaseType::Uuid),
                ResultColumn::new("child_form_value_id", DatabaseType::Uuid),
                ResultColumn::new("initial_created_at", DatabaseType::DateTime)
            ],
        },
        "child forms"
    )?;
    let forms: Result<Vec<_>, String> = result.rows
        .iter()
        .map(|row| {
            let parent_id = required_uuid(row, "parent_form_value_id")?;
            let child_id = required_uuid(row, "child_form_value_id")?;
            if parent_id == child_id {
                return Err("child form points to its own parent form value".to_owned());
            }
            Ok(Form {
                form_id: Some(required_uuid(row, "form_id")?.to_string()),
                form_name: required_text(row, "form_name")?,
                form_label: Some(required_text(row, "form_label")?),
                form_position: required_i32(row, "form_position")?,
                active: Some(required_bool(row, "form_active")?),
                parent_form_value_id: Some(parent_id.to_string()),
                child_form_value_id: Some(child_id.to_string()),
                initial_created_at: optional_datetime(row, "initial_created_at")?,
                form_fields: None,
            })
        })
        .collect();
    let forms = forms?;
    Ok((!forms.is_empty()).then_some(forms))
}

fn populate_fields(
    request: &GetFormFieldsRequest,
    context: &FormContext,
    fields: &mut [Field]
) -> Result<(), String> {
    for field in fields {
        let field_id = field.field_id
            .as_deref()
            .ok_or_else(|| "mapped field has no ID".to_owned())?
            .parse::<Uuid>()
            .map_err(|error| format!("mapped field ID is invalid: {error}"))?;
        let field_type = field.field_type.to_ascii_uppercase();

        match field_type.as_str() {
            "ENUM" => {
                field.enum_options = load_enum_options(request, field_id)?;
            }
            "FORM" => {
                field.field_child_form_id = load_child_form_id(field_id)?;
            }
            "STR" | "BOOL" | "INTEGER" | "FLOAT" | "DATE" | "DATETIME" => {}
            _ => {
                return Err(format!("unsupported field type '{}'", field.field_type));
            }
        }

        field.field_options = load_field_options(request.form_id, field_id)?;
        field.field_value = load_field_value(context, request.form_id, field_id, &field_type)?;
        if field_type == "FORM" && context.root_form_value_id.is_some() {
            field.field_child_forms = load_child_forms(request, context)?;
        }
    }
    Ok(())
}

impl FormFieldSource for MolgenProcessSource {
    fn get_form_fields(
        &self,
        _user_id: &str,
        request: &GetFormFieldsRequest
    ) -> Result<Option<Form>, String> {
        let Some(mut context) = load_context(request)? else {
            return Ok(None);
        };
        let mut fields = load_fields(request)?;
        populate_fields(request, &context, &mut fields)?;
        context.form.form_fields = Some(fields);
        Ok(Some(context.form))
    }
}

fn resolve_recursive_form_value(
    request: &GetRecursiveFormFieldsRequest,
    context: &FormContext
) -> Result<(Uuid, Option<Value>), String> {
    let patient_id = context.patient_id.ok_or_else(||
        "recursive form context has no patient ID".to_owned()
    )?;
    let process_value_id = context.process_value_id.ok_or_else(||
        "recursive form context has no process-value ID".to_owned()
    )?;
    let requested_child = request.child_form_value_id
        .map(DatabaseValue::Uuid)
        .unwrap_or(DatabaseValue::Null(DatabaseType::Uuid));
    let result = execute_query(
        QueryRequest {
            statement: sql_asset(RECURSIVE_FORM_VALUE_QUERY)?,
            parameters: vec![
                DatabaseParameter::new(DatabaseValue::Uuid(request.form_id)),
                DatabaseParameter::new(DatabaseValue::Uuid(patient_id)),
                DatabaseParameter::new(DatabaseValue::Uuid(process_value_id)),
                DatabaseParameter::new(DatabaseValue::Uuid(request.parent_form_value_id)),
                DatabaseParameter::new(requested_child)
            ],
            columns: vec![
                ResultColumn::new("child_form_value_id", DatabaseType::Uuid),
                ResultColumn::new("initial_created_at", DatabaseType::DateTime)
            ],
        },
        "recursive form value"
    )?;
    let row = result.rows
        .first()
        .ok_or_else(|| "recursive form-value query returned no row".to_owned())?;

    Ok((required_uuid(row, "child_form_value_id")?, optional_datetime(row, "initial_created_at")?))
}

impl RecursiveFormFieldSource for MolgenProcessSource {
    fn get_recursive_form_fields(
        &self,
        _user_id: &str,
        request: &GetRecursiveFormFieldsRequest
    ) -> Result<Option<Form>, String> {
        let field_request = GetFormFieldsRequest {
            target: FormFieldTarget::ProcessValue {
                process_value_id: request.process_value_id,
            },
            form_id: request.form_id,
            include_inactive: false,
        };
        let Some(mut context) = load_context(&field_request)? else {
            return Ok(None);
        };
        let (child_form_value_id, initial_created_at) = resolve_recursive_form_value(
            request,
            &context
        )?;

        context.root_form_value_id = Some(child_form_value_id);
        context.form.parent_form_value_id = Some(request.parent_form_value_id.to_string());
        context.form.child_form_value_id = Some(child_form_value_id.to_string());
        context.form.initial_created_at = initial_created_at;

        let mut fields = load_fields(&field_request)?;
        populate_fields(&field_request, &context, &mut fields)?;
        context.form.form_fields = Some(fields);
        Ok(Some(context.form))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_query_uses_typed_identifiers_and_schema() {
        let request = GetFormFieldsRequest {
            target: FormFieldTarget::ProcessValue {
                process_value_id: "11111111-1111-1111-1111-111111111111".parse().unwrap(),
            },
            form_id: "22222222-2222-2222-2222-222222222222".parse().unwrap(),
            include_inactive: false,
        };
        let (is_template, target_id) = match request.target {
            FormFieldTarget::Template { process_id } => (true, process_id),
            FormFieldTarget::ProcessValue { process_value_id } => (false, process_value_id),
        };

        assert!(!is_template);
        assert_eq!(target_id.to_string(), "11111111-1111-1111-1111-111111111111");
        assert!(sql_asset(CONTEXT_QUERY).unwrap().contains("@p4"));
        assert!(sql_asset(FIELDS_QUERY).unwrap().contains("field_order"));
    }

    #[test]
    fn field_option_attributes_are_parsed_as_objects_only() {
        let attributes = parse_option_attributes(
            Some(
                r#"[{"id":"11111111-1111-1111-1111-111111111111","active":false,"attribute":"highlighted"}]"#.to_owned()
            )
        )
            .unwrap()
            .unwrap();
        assert_eq!(attributes.len(), 1);
        assert_eq!(attributes[0].id.as_deref(), Some("11111111-1111-1111-1111-111111111111"));
        assert_eq!(attributes[0].active, Some(false));
        assert_eq!(attributes[0].option_attribute, "highlighted");

        assert!(
            parse_option_attributes(Some(r#"["required","visible"]"#.to_owned())).is_err(),
            "string-array attributes must be rejected"
        );
        assert_eq!(parse_option_attributes(None).unwrap(), None);
        assert_eq!(parse_option_attributes(Some("[]".to_owned())).unwrap(), None);
    }

    #[test]
    fn field_options_query_reads_attributes_without_changing_option_row_cardinality() {
        let query = sql_asset(FIELD_OPTIONS_QUERY).unwrap();
        assert!(query.contains("FROM field_option_attributes AS attribute_row"));
        assert!(query.contains("attribute_row.field_option_id = option_row.id"));
        assert!(query.contains("attribute_row.id AS id"));
        assert!(query.contains("attribute_row.active AS active"));
        assert!(query.contains("attribute_row.option_attribute AS attribute"));
        assert!(query.contains("FOR JSON PATH"));
        assert!(query.contains("AS option_attributes"));
    }

    #[test]
    fn field_option_child_labels_become_value_lists() {
        let option_id = "33333333-3333-3333-3333-333333333333".parse().unwrap();
        let result = ResultSet {
            rows: vec![DatabaseRow {
                columns: vec![
                    DatabaseContracts::DatabaseColumn {
                        name: "option_id".to_owned(),
                        value: DatabaseValue::Uuid(option_id),
                    },
                    DatabaseContracts::DatabaseColumn {
                        name: "option_name".to_owned(),
                        value: DatabaseValue::Text("CHILD_FORMVALUE_LABEL".to_owned()),
                    },
                    DatabaseContracts::DatabaseColumn {
                        name: "option_value".to_owned(),
                        value: DatabaseValue::Text("a,b".to_owned()),
                    },
                    DatabaseContracts::DatabaseColumn {
                        name: "option_active".to_owned(),
                        value: DatabaseValue::Bool(true),
                    }
                ],
            }],
        };
        let row = &result.rows[0];
        let raw = optional_text(row, "option_value").unwrap().unwrap();
        let values: Vec<_> = raw.split(',').map(str::to_owned).collect();

        assert_eq!(values, vec!["a".to_owned(), "b".to_owned()]);
    }
}
