//! Molgen persistence adapter for the normalized ProcessTracker process view.

use crate::{
    Adapters::Reading::{ Molgen::MolgenProcessSource, MolgenProcessViewRows::compile_filter },
    Application::process_view::{ GetProcessViewRequest, ProcessViewSource },
};
use FilterContracts::FilterRoot;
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
    field::Field,
    process_view::{ Identifier, ProcessViewPatient, Sex, ViewByForm, ViewByPatient },
};
use rust_embed::RustEmbed;
use std::collections::{ HashMap, HashSet };
use uuid::Uuid;

#[derive(RustEmbed)]
#[folder = "sql/"]
struct SqlAssets;

const PROCESS_VIEW_QUERY: &str = "get_process_view.sql";

#[derive(Debug, Clone, PartialEq, Eq)]
struct ViewQueryOptions {
    sort_column: String,
    dynamic_sort: bool,
    descending: bool,
    offset: i64,
    fetch: Option<i64>,
}

impl Default for ViewQueryOptions {
    fn default() -> Self {
        Self {
            sort_column: "Id".to_owned(),
            dynamic_sort: false,
            descending: false,
            offset: 0,
            fetch: None,
        }
    }
}

fn static_sort_column(value: &str) -> Option<&'static str> {
    match value.to_ascii_lowercase().as_str() {
        "id" => Some("Id"),
        "processid" => Some("processId"),
        "createdby" => Some("createdBy"),
        "patientid" => Some("patientId"),
        "primary_hospital_id" => Some("primary_hospital_id"),
        "first_name" => Some("first_name"),
        "last_name" => Some("last_name"),
        "date_of_birth" => Some("date_of_birth"),
        "sex" => Some("sex"),
        _ => None,
    }
}

fn query_options(root: Option<&FilterRoot>) -> Result<ViewQueryOptions, String> {
    let Some(root) = root else {
        return Ok(ViewQueryOptions::default());
    };
    let properties = &root.tablefilterquery.properties;
    let mut options = ViewQueryOptions::default();
    if let Some(sorting) = properties.sorting.as_ref() {
        options.descending = sorting.order.eq_ignore_ascii_case("DESC");
        if sorting.type_field.eq_ignore_ascii_case("ID") {
            options.sort_column = sorting.column
                .parse::<Uuid>()
                .map_err(|_| format!("dynamic sort column '{}' is not a UUID", sorting.column))?
                .to_string();
            options.dynamic_sort = true;
        } else if let Some(column) = static_sort_column(&sorting.column) {
            options.sort_column = column.to_owned();
        } else {
            return Err(format!("unsupported static sort column '{}'", sorting.column));
        }
    }
    if let Some(start) = properties.startrow.as_ref() {
        if start.minimum < 0 {
            return Err("view-row offset must not be negative".to_owned());
        }
        options.offset = start.minimum;
    }
    if let Some(end) = properties.endrow.as_ref() {
        if end.maximum < 0 {
            return Err("view-row limit must not be negative".to_owned());
        }
        options.fetch = Some(end.maximum);
    }
    Ok(options)
}

fn execute_query(request: QueryRequest) -> Result<ResultSet, String> {
    PluginContracts::ApiContract::execute_database_query(
        DatabaseRequest::Query(request),
        "process-view"
    )
}

fn build_query(request: &GetProcessViewRequest) -> Result<QueryRequest, String> {
    let filter = crate::Adapters::Reading::MolgenProcessViewRows::parse_filter(
        request.filter.as_ref()
    )?;
    let statement = read_sql_asset::<SqlAssets>(PROCESS_VIEW_QUERY).ok_or_else(||
        format!("ProcessTracker SQL asset '{PROCESS_VIEW_QUERY}' is missing")
    )?;
    let options = query_options(filter.as_ref())?;
    Ok(QueryRequest {
        statement,
        parameters: vec![
            DatabaseParameter::new(DatabaseValue::Uuid(request.process_id)),
            DatabaseParameter::new(DatabaseValue::Text(compile_filter(filter.as_ref())?)),
            DatabaseParameter::new(DatabaseValue::Text(options.sort_column)),
            DatabaseParameter::new(DatabaseValue::Bool(options.dynamic_sort)),
            DatabaseParameter::new(DatabaseValue::Bool(options.descending)),
            DatabaseParameter::new(DatabaseValue::I64(options.offset)),
            DatabaseParameter::new(
                options.fetch
                    .map(DatabaseValue::I64)
                    .unwrap_or(DatabaseValue::Null(DatabaseType::I64))
            ),
            DatabaseParameter::new(DatabaseValue::Bool(request.include_inactives))
        ],
        columns: vec![
            ResultColumn::new("page_position", DatabaseType::I64),
            ResultColumn::new("process_value_id", DatabaseType::Uuid),
            ResultColumn::new("process_value_active", DatabaseType::Bool),
            ResultColumn::new("patient_id", DatabaseType::Uuid),
            ResultColumn::new("primary_hospital_id", DatabaseType::Text),
            ResultColumn::new("first_name", DatabaseType::Text),
            ResultColumn::new("last_name", DatabaseType::Text),
            ResultColumn::new("date_of_birth", DatabaseType::Date),
            ResultColumn::new("sex", DatabaseType::Text),
            ResultColumn::new("form_id", DatabaseType::Uuid),
            ResultColumn::new("form_position", DatabaseType::I32),
            ResultColumn::new("field_id", DatabaseType::Uuid),
            ResultColumn::new("field_label", DatabaseType::Text),
            ResultColumn::new("field_name", DatabaseType::Text),
            ResultColumn::new("field_abbreviation", DatabaseType::Text),
            ResultColumn::new("field_type", DatabaseType::Text),
            ResultColumn::new("field_position", DatabaseType::I32),
            ResultColumn::new("field_active", DatabaseType::Bool),
            ResultColumn::new("text_value", DatabaseType::Text),
            ResultColumn::new("bool_value", DatabaseType::Bool),
            ResultColumn::new("date_value", DatabaseType::DateTime),
            ResultColumn::new("number_value", DatabaseType::F64),
            ResultColumn::new("enum_value", DatabaseType::Text),
            ResultColumn::new("identifier_type", DatabaseType::Text),
            ResultColumn::new("identifier_value", DatabaseType::Text)
        ],
    })
}

fn required_text(row: &DatabaseRow, name: &str) -> Result<String, String> {
    match row.get(name) {
        Some(DatabaseValue::Text(value)) => Ok(value.clone()),
        Some(DatabaseValue::Null(_)) => Err(format!("process-view column '{name}' is NULL")),
        Some(_) => Err(format!("process-view column '{name}' has an unexpected type")),
        None => Err(format!("process-view column '{name}' is missing")),
    }
}

fn required_uuid(row: &DatabaseRow, name: &str) -> Result<Uuid, String> {
    match row.get(name) {
        Some(DatabaseValue::Uuid(value)) => Ok(*value),
        Some(DatabaseValue::Null(_)) => Err(format!("process-view column '{name}' is NULL")),
        Some(_) => Err(format!("process-view column '{name}' has an unexpected type")),
        None => Err(format!("process-view column '{name}' is missing")),
    }
}

fn required_i32(row: &DatabaseRow, name: &str) -> Result<i32, String> {
    match row.get(name) {
        Some(DatabaseValue::I32(value)) => Ok(*value),
        Some(DatabaseValue::Null(_)) => Err(format!("process-view column '{name}' is NULL")),
        Some(_) => Err(format!("process-view column '{name}' has an unexpected type")),
        None => Err(format!("process-view column '{name}' is missing")),
    }
}

fn required_bool(row: &DatabaseRow, name: &str) -> Result<bool, String> {
    match row.get(name) {
        Some(DatabaseValue::Bool(value)) => Ok(*value),
        Some(DatabaseValue::Null(_)) => Err(format!("process-view column '{name}' is NULL")),
        Some(_) => Err(format!("process-view column '{name}' has an unexpected type")),
        None => Err(format!("process-view column '{name}' is missing")),
    }
}

fn optional_text(row: &DatabaseRow, name: &str) -> Result<Option<String>, String> {
    match row.get(name) {
        Some(DatabaseValue::Text(value)) => Ok(Some(value.clone())),
        Some(DatabaseValue::Null(DatabaseType::Text)) => Ok(None),
        Some(_) => Err(format!("process-view column '{name}' has an unexpected type")),
        None => Err(format!("process-view column '{name}' is missing")),
    }
}

fn field_value(row: &DatabaseRow, field_type: &str) -> Result<serde_json::Value, String> {
    match field_type.to_ascii_uppercase().as_str() {
        "STR" =>
            Ok(
                optional_text(row, "text_value")?
                    .map(serde_json::Value::from)
                    .unwrap_or(serde_json::Value::Null)
            ),
        "BOOL" =>
            match row.get("bool_value") {
                Some(DatabaseValue::Bool(value)) => Ok((*value).into()),
                Some(DatabaseValue::Null(DatabaseType::Bool)) => Ok(serde_json::Value::Null),
                _ => Err("process-view column 'bool_value' has an unexpected type".to_owned()),
            }
        "DATE" =>
            match row.get("date_value") {
                Some(DatabaseValue::DateTime(value)) => Ok(value.date().to_string().into()),
                Some(DatabaseValue::Null(DatabaseType::DateTime)) => Ok(serde_json::Value::Null),
                _ => Err("process-view column 'date_value' has an unexpected type".to_owned()),
            }
        "FLOAT" | "INTEGER" =>
            match row.get("number_value") {
                Some(DatabaseValue::F64(value)) => Ok((*value).into()),
                Some(DatabaseValue::Null(DatabaseType::F64)) => Ok(serde_json::Value::Null),
                _ => Err("process-view column 'number_value' has an unexpected type".to_owned()),
            }
        "ENUM" =>
            Ok(
                optional_text(row, "enum_value")?
                    .map(serde_json::Value::from)
                    .unwrap_or(serde_json::Value::Null)
            ),
        _ => Ok(serde_json::Value::Null),
    }
}

struct PatientAccumulator {
    view: ViewByPatient,
    forms: Vec<(i32, ViewByForm)>,
    identifier_keys: HashSet<(String, String)>,
}

fn map_result(result_set: ResultSet) -> Result<Vec<ViewByPatient>, String> {
    let mut patients = Vec::<PatientAccumulator>::new();
    let mut process_value_indexes = HashMap::<Uuid, usize>::new();

    for row in &result_set.rows {
        let process_value_id = required_uuid(row, "process_value_id")?;
        let patient_id = required_uuid(row, "patient_id")?;
        let index = match process_value_indexes.get(&process_value_id) {
            Some(index) => *index,
            None => {
                let date_of_birth = match row.get("date_of_birth") {
                    Some(DatabaseValue::Date(value)) => serde_json::Value::from(value.to_string()),
                    Some(DatabaseValue::Null(DatabaseType::Date)) => serde_json::Value::from(""),
                    _ => {
                        return Err(
                            "process-view column 'date_of_birth' has an unexpected type".to_owned()
                        );
                    }
                };
                let sex = match required_text(row, "sex")?.as_str() {
                    "f" => Sex::Female,
                    "m" => Sex::Male,
                    _ => Sex::Unknown,
                };
                let index = patients.len();
                patients.push(PatientAccumulator {
                    view: ViewByPatient {
                        process_value_id: process_value_id.to_string(),
                        active: required_bool(row, "process_value_active")?,
                        patient: ProcessViewPatient {
                            id: Some(patient_id.to_string()),
                            first_name: required_text(row, "first_name")?,
                            last_name: required_text(row, "last_name")?,
                            primary_hospital_id: required_text(row, "primary_hospital_id")?,
                            date_of_birth,
                            sex,
                            identifiers: None,
                        },
                        fieldsByForms: Vec::new(),
                    },
                    forms: Vec::new(),
                    identifier_keys: HashSet::new(),
                });
                process_value_indexes.insert(process_value_id, index);
                index
            }
        };
        let patient = &mut patients[index];

        if
            let (Some(identifier_type), Some(identifier_value)) = (
                optional_text(row, "identifier_type")?,
                optional_text(row, "identifier_value")?,
            )
        {
            if patient.identifier_keys.insert((identifier_type.clone(), identifier_value.clone())) {
                patient.view.patient.identifiers.get_or_insert_with(Vec::new).push(Identifier {
                    identifierType: identifier_type,
                    value: Some(identifier_value),
                });
            }
        }

        let form_id = required_uuid(row, "form_id")?.to_string();
        let form_position = required_i32(row, "form_position")?;
        let form_index = patient.forms
            .iter()
            .position(|(_, form)| form.form_id == form_id)
            .unwrap_or_else(|| {
                patient.forms.push((
                    form_position,
                    ViewByForm { form_id: form_id.clone(), fields: Vec::new() },
                ));
                patient.forms.len() - 1
            });
        let field_id = required_uuid(row, "field_id")?.to_string();
        let fields = &mut patient.forms[form_index].1.fields;
        if !fields.iter().any(|field| field.field_id.as_deref() == Some(field_id.as_str())) {
            let field_type = required_text(row, "field_type")?;
            fields.push(Field {
                field_id: Some(field_id),
                field_name: required_text(row, "field_name")?,
                field_abbreviation: optional_text(row, "field_abbreviation")?,
                field_label: optional_text(row, "field_label")?,
                field_type: field_type.clone(),
                field_value: field_value(row, &field_type)?,
                field_order: Some(required_i32(row, "field_position")?),
                active: Some(required_bool(row, "field_active")?),
                ..Default::default()
            });
        }
    }

    Ok(
        patients
            .into_iter()
            .map(|mut patient| {
                patient.forms.sort_by_key(|(position, _)| *position);
                for (_, form) in &mut patient.forms {
                    form.fields.sort_by_key(|field| field.field_order);
                }
                patient.view.fieldsByForms = patient.forms
                    .into_iter()
                    .map(|(_, form)| form)
                    .collect();
                patient.view
            })
            .collect()
    )
}

impl ProcessViewSource for MolgenProcessSource {
    fn get_process_view(
        &self,
        _user_id: &str,
        request: &GetProcessViewRequest
    ) -> Result<Vec<ViewByPatient>, String> {
        map_result(execute_query(build_query(request)?)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use DatabaseContracts::DatabaseColumn;

    #[test]
    fn result_maps_process_value_identity_and_active_state() {
        let process_value_id = Uuid::from_u128(1);
        let patient_id = Uuid::from_u128(2);
        let row = DatabaseRow {
            columns: vec![
                ("process_value_id", DatabaseValue::Uuid(process_value_id)),
                ("process_value_active", DatabaseValue::Bool(false)),
                ("patient_id", DatabaseValue::Uuid(patient_id)),
                ("primary_hospital_id", DatabaseValue::Text("hospital-1".to_owned())),
                ("first_name", DatabaseValue::Text("Ada".to_owned())),
                ("last_name", DatabaseValue::Text("Lovelace".to_owned())),
                ("date_of_birth", DatabaseValue::Null(DatabaseType::Date)),
                ("sex", DatabaseValue::Text("f".to_owned())),
                ("form_id", DatabaseValue::Uuid(Uuid::from_u128(3))),
                ("form_position", DatabaseValue::I32(0)),
                ("field_id", DatabaseValue::Uuid(Uuid::from_u128(4))),
                ("field_label", DatabaseValue::Null(DatabaseType::Text)),
                ("field_name", DatabaseValue::Text("sample".to_owned())),
                ("field_abbreviation", DatabaseValue::Null(DatabaseType::Text)),
                ("field_type", DatabaseValue::Text("STR".to_owned())),
                ("field_position", DatabaseValue::I32(0)),
                ("field_active", DatabaseValue::Bool(true)),
                ("text_value", DatabaseValue::Text("value".to_owned())),
                ("bool_value", DatabaseValue::Null(DatabaseType::Bool)),
                ("date_value", DatabaseValue::Null(DatabaseType::DateTime)),
                ("number_value", DatabaseValue::Null(DatabaseType::F64)),
                ("enum_value", DatabaseValue::Null(DatabaseType::Text)),
                ("identifier_type", DatabaseValue::Null(DatabaseType::Text)),
                ("identifier_value", DatabaseValue::Null(DatabaseType::Text)),
            ].into_iter().map(|(name, value)| DatabaseColumn {
                name: name.to_owned(),
                value,
            }).collect(),
        };

        let rows = map_result(ResultSet { rows: vec![row] }).expect("view row should map");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].process_value_id, process_value_id.to_string());
        assert!(!rows[0].active);
        assert_eq!(rows[0].patient.id, Some(patient_id.to_string()));
    }

    #[test]
    fn query_has_a_stable_schema_and_typed_parameters() {
        let query = build_query(
            &(GetProcessViewRequest {
                process_id: "11111111-1111-1111-1111-111111111111".parse().unwrap(),
                filter: None,
                include_inactives: true,
            })
        ).expect("embedded process-view SQL must exist");

        assert_eq!(query.parameters.len(), 8);
        assert_eq!(query.columns.len(), 25);
        assert!(matches!(&query.parameters[0].value, DatabaseValue::Uuid(_)));
        assert_eq!(&query.parameters[1].value, &DatabaseValue::Text("[]".to_owned()));
        assert_eq!(&query.parameters[7].value, &DatabaseValue::Bool(true));
        assert!(
            query.columns.contains(&ResultColumn::new("process_value_active", DatabaseType::Bool))
        );
        assert!(query.statement.contains("AND (@includeInactives = 1 OR pv.active = 1)"));
        assert!(!query.statement.contains("rankedInactiveProcessValues"));
        assert!(!query.statement.contains("inactive_rank"));
        assert!(!query.statement.contains("created_at DESC"));
        assert!(!query.statement.contains("PIVOT"));

        let active_only_query = build_query(
            &(GetProcessViewRequest {
                process_id: "11111111-1111-1111-1111-111111111111".parse().unwrap(),
                filter: None,
                include_inactives: false,
            })
        ).expect("embedded process-view SQL must exist for active-only request");
        assert_eq!(&active_only_query.parameters[7].value, &DatabaseValue::Bool(false));
        assert!(active_only_query.statement.contains("AND (@includeInactives = 1 OR pv.active = 1)"));
    }
}
