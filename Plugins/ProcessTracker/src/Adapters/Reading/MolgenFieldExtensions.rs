//! Molgen persistence adapter for ProcessTracker field extensions.

use crate::{
    Adapters::Reading::Molgen::MolgenProcessSource,
    Application::field_extensions::{ FieldExtensionSource, GetFieldExtensionRequest },
};
use Common::Database::read_sql_asset;
use DatabaseContracts::{
    DatabaseParameter,
    DatabaseRequest,
    DatabaseResponse,
    DatabaseRow,
    DatabaseType,
    DatabaseValue,
    QueryRequest,
    ResultColumn,
    ResultSet,
};
use Entities::Data::FieldExtensions::FieldExtensions;
use rust_embed::RustEmbed;
use serde_json::Value;
use uuid::Uuid;

#[derive(RustEmbed)]
#[folder = "sql/"]
struct SqlAssets;

const DATABASE_PLUGIN: &str = "MolgenDB";
const UNIQUE_VALUES_QUERY: &str = "get_unique_field_values.sql";
const UNIQUE_OPTION: &str = "unique_fieldvalue";

fn execute_query(request: QueryRequest) -> Result<ResultSet, String> {
    let plugin_dir = UseCases::GetPluginDatabaseConfigPath(DATABASE_PLUGIN)
        .to_string_lossy()
        .to_string();
    UseCases::Plugin::Factory
        ::load_plugin_if_missing(DATABASE_PLUGIN, &plugin_dir)
        .map_err(|error| error.to_string())?;

    let response = UseCases::Plugin::Factory
        ::with_plugin_by_name(DATABASE_PLUGIN, |plugin| {
            plugin.execute_database(DatabaseRequest::Query(request))
        })
        .ok_or_else(|| "MolgenDB plugin is not loaded".to_owned())?
        .map_err(|error| error.to_string())?;

    match response {
        DatabaseResponse::Query(result_set) => Ok(result_set),
        DatabaseResponse::Execute(_) => {
            Err("MolgenDB returned an execution result for a field-extension query".to_owned())
        }
    }
}

fn required_text(row: &DatabaseRow, name: &str) -> Result<String, String> {
    match row.get(name) {
        Some(DatabaseValue::Text(value)) => Ok(value.clone()),
        Some(DatabaseValue::Null(_)) => Err(format!("field-extension column '{name}' is NULL")),
        Some(_) => Err(format!("field-extension column '{name}' has an unexpected type")),
        None => Err(format!("field-extension column '{name}' is missing")),
    }
}

fn required_uuid(row: &DatabaseRow, name: &str) -> Result<Uuid, String> {
    match row.get(name) {
        Some(DatabaseValue::Uuid(value)) => Ok(*value),
        Some(DatabaseValue::Null(_)) => Err(format!("field-extension column '{name}' is NULL")),
        Some(_) => Err(format!("field-extension column '{name}' has an unexpected type")),
        None => Err(format!("field-extension column '{name}' is missing")),
    }
}

fn optional_text(row: &DatabaseRow, name: &str) -> Result<Option<String>, String> {
    match row.get(name) {
        Some(DatabaseValue::Text(value)) => Ok(Some(value.clone())),
        Some(DatabaseValue::Null(DatabaseType::Text)) => Ok(None),
        Some(_) => Err(format!("field-extension column '{name}' has an unexpected type")),
        None => Err(format!("field-extension column '{name}' is missing")),
    }
}

fn optional_bool(row: &DatabaseRow, name: &str) -> Result<Option<bool>, String> {
    match row.get(name) {
        Some(DatabaseValue::Bool(value)) => Ok(Some(*value)),
        Some(DatabaseValue::Null(DatabaseType::Bool)) => Ok(None),
        Some(_) => Err(format!("field-extension column '{name}' has an unexpected type")),
        None => Err(format!("field-extension column '{name}' is missing")),
    }
}

fn optional_f64(row: &DatabaseRow, name: &str) -> Result<Option<f64>, String> {
    match row.get(name) {
        Some(DatabaseValue::F64(value)) => Ok(Some(*value)),
        Some(DatabaseValue::Null(DatabaseType::F64)) => Ok(None),
        Some(_) => Err(format!("field-extension column '{name}' has an unexpected type")),
        None => Err(format!("field-extension column '{name}' is missing")),
    }
}

fn optional_datetime(row: &DatabaseRow, name: &str) -> Result<Option<String>, String> {
    match row.get(name) {
        Some(DatabaseValue::DateTime(value)) => Ok(Some(value.to_string())),
        Some(DatabaseValue::Null(DatabaseType::DateTime)) => Ok(None),
        Some(_) => Err(format!("field-extension column '{name}' has an unexpected type")),
        None => Err(format!("field-extension column '{name}' is missing")),
    }
}

fn optional_uuid(row: &DatabaseRow, name: &str) -> Result<Option<Uuid>, String> {
    match row.get(name) {
        Some(DatabaseValue::Uuid(value)) => Ok(Some(*value)),
        Some(DatabaseValue::Null(DatabaseType::Uuid)) => Ok(None),
        Some(_) => Err(format!("field-extension column '{name}' has an unexpected type")),
        None => Err(format!("field-extension column '{name}' is missing")),
    }
}

fn map_unique_value(row: &DatabaseRow, field_type: &str) -> Result<Value, String> {
    match field_type.to_ascii_lowercase().as_str() {
        "str" => Ok(optional_text(row, "text_value")?.map(Value::from).unwrap_or(Value::Null)),
        "bool" => Ok(optional_bool(row, "bool_value")?.map(Value::from).unwrap_or(Value::Null)),
        "int" | "integer" =>
            Ok(
                optional_f64(row, "number_value")?
                    .map(|value| Value::from(value as i64))
                    .unwrap_or(Value::Null)
            ),
        "float" => Ok(optional_f64(row, "number_value")?.map(Value::from).unwrap_or(Value::Null)),
        "date" =>
            Ok(
                optional_datetime(row, "datetime_value")?
                    .map(|value| Value::from(value.split(' ').next().unwrap_or(&value).to_owned()))
                    .unwrap_or(Value::Null)
            ),
        "datetime" =>
            Ok(optional_datetime(row, "datetime_value")?.map(Value::from).unwrap_or(Value::Null)),
        "enum" =>
            Ok(
                optional_uuid(row, "enum_value")?
                    .map(|value| Value::from(value.to_string()))
                    .unwrap_or(Value::Null)
            ),
        unsupported => Err(format!("unsupported unique-value field type '{unsupported}'")),
    }
}

fn build_query(request: &GetFieldExtensionRequest) -> Result<QueryRequest, String> {
    let statement = read_sql_asset::<SqlAssets>(UNIQUE_VALUES_QUERY).ok_or_else(||
        format!("ProcessTracker SQL asset '{UNIQUE_VALUES_QUERY}' is missing")
    )?;
    Ok(QueryRequest {
        statement,
        parameters: vec![
            DatabaseParameter::new(DatabaseValue::Uuid(request.form_id)),
            DatabaseParameter::new(DatabaseValue::Uuid(request.field_id)),
            DatabaseParameter::new(DatabaseValue::Text(UNIQUE_OPTION.to_owned()))
        ],
        columns: vec![
            ResultColumn::new("form_value_id", DatabaseType::Uuid),
            ResultColumn::new("field_type", DatabaseType::Text),
            ResultColumn::new("text_value", DatabaseType::Text),
            ResultColumn::new("bool_value", DatabaseType::Bool),
            ResultColumn::new("number_value", DatabaseType::F64),
            ResultColumn::new("datetime_value", DatabaseType::DateTime),
            ResultColumn::new("enum_value", DatabaseType::Uuid)
        ],
    })
}

fn map_result(
    result_set: ResultSet,
    excluded_form_value_id: Option<Uuid>
) -> Result<Option<FieldExtensions>, String> {
    let mut values = Vec::new();
    for row in &result_set.rows {
        if Some(required_uuid(row, "form_value_id")?) == excluded_form_value_id {
            continue;
        }
        let field_type = required_text(row, "field_type")?;
        let value = map_unique_value(row, &field_type)?;
        if !value.is_null() {
            values.push(value);
        }
    }

    Ok(
        (!values.is_empty()).then_some(FieldExtensions {
            unique_field_values: Some(values),
        })
    )
}

impl FieldExtensionSource for MolgenProcessSource {
    fn get_field_extension(
        &self,
        _user_id: &str,
        request: &GetFieldExtensionRequest
    ) -> Result<Option<FieldExtensions>, String> {
        if !request.requests_unique_values() {
            return Ok(None);
        }
        map_result(execute_query(build_query(request)?)?, request.form_value_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use DatabaseContracts::DatabaseColumn;

    #[test]
    fn query_uses_typed_ids_and_an_explicit_schema() {
        let request = GetFieldExtensionRequest {
            form_id: "11111111-1111-1111-1111-111111111111".parse().unwrap(),
            field_id: "22222222-2222-2222-2222-222222222222".parse().unwrap(),
            option_names: vec![UNIQUE_OPTION.to_owned()],
            form_value_id: None,
        };
        let query = build_query(&request).expect("embedded unique-value SQL must exist");

        assert_eq!(query.parameters.len(), 3);
        assert_eq!(query.columns.len(), 7);
        assert!(query.statement.contains("AuthorizedOption"));
    }

    #[test]
    fn owner_form_value_is_removed() {
        let owner_id = "33333333-3333-3333-3333-333333333333".parse().unwrap();
        let result = map_result(
            ResultSet {
                rows: vec![DatabaseRow {
                    columns: vec![
                        DatabaseColumn {
                            name: "form_value_id".to_owned(),
                            value: DatabaseValue::Uuid(owner_id),
                        },
                        DatabaseColumn {
                            name: "field_type".to_owned(),
                            value: DatabaseValue::Text("str".to_owned()),
                        },
                        DatabaseColumn {
                            name: "text_value".to_owned(),
                            value: DatabaseValue::Text("owner".to_owned()),
                        },
                        DatabaseColumn {
                            name: "bool_value".to_owned(),
                            value: DatabaseValue::Null(DatabaseType::Bool),
                        },
                        DatabaseColumn {
                            name: "number_value".to_owned(),
                            value: DatabaseValue::Null(DatabaseType::F64),
                        },
                        DatabaseColumn {
                            name: "datetime_value".to_owned(),
                            value: DatabaseValue::Null(DatabaseType::DateTime),
                        },
                        DatabaseColumn {
                            name: "enum_value".to_owned(),
                            value: DatabaseValue::Null(DatabaseType::Uuid),
                        }
                    ],
                }],
            },
            Some(owner_id)
        ).expect("valid rows should map");

        assert!(result.is_none());
    }
}
