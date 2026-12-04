//! Molgen persistence adapter for ProcessTracker process-list source ports.

use crate::Application::{
    form_lists::{ GetProcessFormsRequest, ProcessFormSource, ProcessFormTarget },
    patient_processes::{ ListPatientProcessesRequest, PatientProcessSource },
    process_templates::{ ListProcessTemplatesRequest, ProcessTemplateSource },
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
use crate::Entities::{ form::Form, process::Process };
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "sql/"]
struct SqlAssets;

const PROCESS_FORMS_QUERY: &str = "get_process_forms.sql";
const PATIENT_PROCESS_QUERY: &str = "list_patient_processes.sql";
const PROCESS_TEMPLATE_QUERY: &str = "list_process_templates.sql";

#[derive(Debug, Default)]
pub(crate) struct MolgenProcessSource;

fn required_text(row: &DatabaseRow, name: &str) -> Result<String, String> {
    match row.get(name) {
        Some(DatabaseValue::Text(value)) => Ok(value.clone()),
        Some(DatabaseValue::Null(_)) => Err(format!("process column '{name}' is NULL")),
        Some(_) => Err(format!("process column '{name}' has an unexpected type")),
        None => Err(format!("process column '{name}' is missing")),
    }
}

fn required_uuid(row: &DatabaseRow, name: &str) -> Result<String, String> {
    match row.get(name) {
        Some(DatabaseValue::Uuid(value)) => Ok(value.to_string()),
        Some(DatabaseValue::Null(_)) => Err(format!("process column '{name}' is NULL")),
        Some(_) => Err(format!("process column '{name}' has an unexpected type")),
        None => Err(format!("process column '{name}' is missing")),
    }
}

fn required_bool(row: &DatabaseRow, name: &str) -> Result<bool, String> {
    match row.get(name) {
        Some(DatabaseValue::Bool(value)) => Ok(*value),
        Some(DatabaseValue::Null(_)) => Err(format!("process column '{name}' is NULL")),
        Some(_) => Err(format!("process column '{name}' has an unexpected type")),
        None => Err(format!("process column '{name}' is missing")),
    }
}

fn required_i32(row: &DatabaseRow, name: &str) -> Result<i32, String> {
    match row.get(name) {
        Some(DatabaseValue::I32(value)) => Ok(*value),
        Some(DatabaseValue::Null(_)) => Err(format!("process column '{name}' is NULL")),
        Some(_) => Err(format!("process column '{name}' has an unexpected type")),
        None => Err(format!("process column '{name}' is missing")),
    }
}

fn required_datetime_value(row: &DatabaseRow, name: &str) -> Result<serde_json::Value, String> {
    match row.get(name) {
        Some(DatabaseValue::DateTime(value)) => {
            Ok(
                serde_json::Value::from(
                    value.format(crate::Support::DATABASE_TIMESTAMP_FORMAT).to_string()
                )
            )
        }
        Some(DatabaseValue::Null(_)) => Err(format!("process column '{name}' is NULL")),
        Some(_) => Err(format!("process column '{name}' has an unexpected type")),
        None => Err(format!("process column '{name}' is missing")),
    }
}

fn optional_uuid(row: &DatabaseRow, name: &str) -> Result<Option<String>, String> {
    match row.get(name) {
        Some(DatabaseValue::Uuid(value)) => Ok(Some(value.to_string())),
        Some(DatabaseValue::Null(DatabaseType::Uuid)) => Ok(None),
        Some(_) => Err(format!("process column '{name}' has an unexpected type")),
        None => Err(format!("process column '{name}' is missing")),
    }
}

fn optional_datetime_value(
    row: &DatabaseRow,
    name: &str
) -> Result<Option<serde_json::Value>, String> {
    match row.get(name) {
        Some(DatabaseValue::DateTime(value)) => {
            Ok(
                Some(
                    serde_json::Value::from(
                        value.format(crate::Support::DATABASE_TIMESTAMP_FORMAT).to_string()
                    )
                )
            )
        }
        Some(DatabaseValue::Null(DatabaseType::DateTime)) => Ok(None),
        Some(_) => Err(format!("process column '{name}' has an unexpected type")),
        None => Err(format!("process column '{name}' is missing")),
    }
}

fn map_result_set(result_set: ResultSet) -> Result<Vec<Process>, String> {
    result_set.rows
        .iter()
        .map(|row| {
            Ok(Process {
                process_id: Some(required_uuid(row, "process_id")?),
                process_name: required_text(row, "process_name")?,
                current_step: Some(1),
                active: Some(required_bool(row, "active")?),
                ..Default::default()
            })
        })
        .collect()
}

fn build_query(request: &ListProcessTemplatesRequest) -> Result<QueryRequest, String> {
    let statement = read_sql_asset::<SqlAssets>(PROCESS_TEMPLATE_QUERY).ok_or_else(||
        format!("ProcessTracker SQL asset '{PROCESS_TEMPLATE_QUERY}' is missing")
    )?;

    Ok(QueryRequest {
        statement,
        parameters: vec![DatabaseParameter::new(DatabaseValue::Bool(request.include_inactive))],
        columns: vec![
            ResultColumn::new("process_id", DatabaseType::Uuid),
            ResultColumn::new("process_name", DatabaseType::Text),
            ResultColumn::new("active", DatabaseType::Bool)
        ],
    })
}

fn map_patient_process_result_set(result_set: ResultSet) -> Result<Vec<Process>, String> {
    result_set.rows
        .iter()
        .map(|row| {
            Ok(Process {
                process_id: Some(required_uuid(row, "process_id")?),
                process_name: required_text(row, "process_name")?,
                process_value_id: Some(required_uuid(row, "process_value_id")?),
                current_step: Some(required_i32(row, "current_step")?),
                active: Some(required_bool(row, "active")?),
                initial_created_at: Some(required_datetime_value(row, "initial_created_at")?),
                ..Default::default()
            })
        })
        .collect()
}

fn build_patient_process_query(
    request: &ListPatientProcessesRequest
) -> Result<QueryRequest, String> {
    let statement = read_sql_asset::<SqlAssets>(PATIENT_PROCESS_QUERY).ok_or_else(||
        format!("ProcessTracker SQL asset '{PATIENT_PROCESS_QUERY}' is missing")
    )?;

    Ok(QueryRequest {
        statement,
        parameters: vec![DatabaseParameter::new(DatabaseValue::Uuid(request.patient_id))],
        columns: vec![
            ResultColumn::new("process_id", DatabaseType::Uuid),
            ResultColumn::new("process_name", DatabaseType::Text),
            ResultColumn::new("process_value_id", DatabaseType::Uuid),
            ResultColumn::new("current_step", DatabaseType::I32),
            ResultColumn::new("active", DatabaseType::Bool),
            ResultColumn::new("initial_created_at", DatabaseType::DateTime)
        ],
    })
}

fn map_process_forms_result_set(result_set: ResultSet) -> Result<Option<Process>, String> {
    let Some(first) = result_set.rows.first() else {
        return Ok(None);
    };

    let process_id = required_uuid(first, "process_id")?;
    let process_name = required_text(first, "process_name")?;
    let process_active = required_bool(first, "process_active")?;
    let process_value_id = optional_uuid(first, "process_value_id")?;
    let current_step = required_i32(first, "current_step")?;
    let initial_created_at = optional_datetime_value(first, "initial_created_at")?;
    let mut forms = Vec::new();

    for row in &result_set.rows {
        if required_uuid(row, "process_id")? != process_id {
            return Err("process-form result contains more than one process".to_owned());
        }

        let Some(form_id) = optional_uuid(row, "form_id")? else {
            continue;
        };
        forms.push(Form {
            form_id: Some(form_id),
            form_name: required_text(row, "form_name")?,
            form_label: Some(required_text(row, "form_label")?),
            form_position: required_i32(row, "form_position")?,
            active: Some(required_bool(row, "form_active")?),
            form_fields: None,
            ..Default::default()
        });
    }

    Ok(
        Some(Process {
            process_id: Some(process_id),
            process_name,
            process_value_id,
            current_step: Some(current_step),
            active: Some(process_active),
            initial_created_at,
            forms: Some(forms),
        })
    )
}

fn build_process_forms_query(request: &GetProcessFormsRequest) -> Result<QueryRequest, String> {
    let statement = read_sql_asset::<SqlAssets>(PROCESS_FORMS_QUERY).ok_or_else(||
        format!("ProcessTracker SQL asset '{PROCESS_FORMS_QUERY}' is missing")
    )?;
    let (is_template, target_id) = match request.target {
        ProcessFormTarget::Template { process_id } => (true, process_id),
        ProcessFormTarget::ProcessValue { process_value_id } => (false, process_value_id),
    };

    Ok(QueryRequest {
        statement,
        parameters: vec![
            DatabaseParameter::new(DatabaseValue::Bool(is_template)),
            DatabaseParameter::new(DatabaseValue::Uuid(target_id)),
            DatabaseParameter::new(DatabaseValue::Bool(request.include_inactive))
        ],
        columns: vec![
            ResultColumn::new("process_id", DatabaseType::Uuid),
            ResultColumn::new("process_name", DatabaseType::Text),
            ResultColumn::new("process_active", DatabaseType::Bool),
            ResultColumn::new("process_value_id", DatabaseType::Uuid),
            ResultColumn::new("current_step", DatabaseType::I32),
            ResultColumn::new("initial_created_at", DatabaseType::DateTime),
            ResultColumn::new("form_id", DatabaseType::Uuid),
            ResultColumn::new("form_name", DatabaseType::Text),
            ResultColumn::new("form_label", DatabaseType::Text),
            ResultColumn::new("form_position", DatabaseType::I32),
            ResultColumn::new("form_active", DatabaseType::Bool)
        ],
    })
}

fn execute_query(request: QueryRequest, operation: &str) -> Result<ResultSet, String> {
    PluginContracts::ApiContract::execute_database_query(DatabaseRequest::Query(request), operation)
}

impl ProcessTemplateSource for MolgenProcessSource {
    fn list_templates(
        &self,
        _user_id: &str,
        request: &ListProcessTemplatesRequest
    ) -> Result<Vec<Process>, String> {
        map_result_set(execute_query(build_query(request)?, "process-template")?)
    }
}

impl PatientProcessSource for MolgenProcessSource {
    fn list_patient_processes(
        &self,
        _user_id: &str,
        request: &ListPatientProcessesRequest
    ) -> Result<Vec<Process>, String> {
        map_patient_process_result_set(
            execute_query(build_patient_process_query(request)?, "patient-process")?
        )
    }
}

impl ProcessFormSource for MolgenProcessSource {
    fn get_process_forms(
        &self,
        _user_id: &str,
        request: &GetProcessFormsRequest
    ) -> Result<Option<Process>, String> {
        map_process_forms_result_set(
            execute_query(build_process_forms_query(request)?, "process-form")?
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use DatabaseContracts::{ DatabaseColumn, DatabaseRow };

    #[test]
    fn maps_neutral_rows_to_process_templates() {
        let process_id = "11111111-1111-1111-1111-111111111111".parse().unwrap();
        let result = map_result_set(ResultSet {
            rows: vec![DatabaseRow {
                columns: vec![
                    DatabaseColumn {
                        name: "process_id".to_owned(),
                        value: DatabaseValue::Uuid(process_id),
                    },
                    DatabaseColumn {
                        name: "process_name".to_owned(),
                        value: DatabaseValue::Text("Example".to_owned()),
                    },
                    DatabaseColumn {
                        name: "active".to_owned(),
                        value: DatabaseValue::Bool(true),
                    }
                ],
            }],
        }).expect("valid result set should map");

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].process_id.as_deref(), Some("11111111-1111-1111-1111-111111111111"));
        assert_eq!(result[0].process_name, "Example");
        assert_eq!(result[0].current_step, Some(1));
        assert_eq!(result[0].active, Some(true));
    }

    #[test]
    fn rejects_missing_columns() {
        let error = map_result_set(ResultSet {
            rows: vec![DatabaseRow::default()],
        }).expect_err("missing columns must fail");

        assert!(error.contains("process_id"));
    }

    #[test]
    fn query_uses_one_typed_flag_and_an_explicit_result_schema() {
        let query = build_query(&(ListProcessTemplatesRequest { include_inactive: true })).expect(
            "embedded process-template SQL must exist"
        );

        assert_eq!(query.parameters, vec![DatabaseParameter::new(DatabaseValue::Bool(true))]);
        assert_eq!(
            query.columns,
            vec![
                ResultColumn::new("process_id", DatabaseType::Uuid),
                ResultColumn::new("process_name", DatabaseType::Text),
                ResultColumn::new("active", DatabaseType::Bool)
            ]
        );
        assert!(query.statement.contains("ROW_NUMBER()"));
        assert!(query.statement.contains("@p1"));
    }

    #[test]
    fn maps_neutral_rows_to_patient_processes() {
        let process_id = "11111111-1111-1111-1111-111111111111".parse().unwrap();
        let process_value_id = "22222222-2222-2222-2222-222222222222".parse().unwrap();
        let initial_created_at = "2024-01-02T03:04:05".parse().unwrap();
        let result = map_patient_process_result_set(ResultSet {
            rows: vec![DatabaseRow {
                columns: vec![
                    DatabaseColumn {
                        name: "process_id".to_owned(),
                        value: DatabaseValue::Uuid(process_id),
                    },
                    DatabaseColumn {
                        name: "process_name".to_owned(),
                        value: DatabaseValue::Text("Example".to_owned()),
                    },
                    DatabaseColumn {
                        name: "process_value_id".to_owned(),
                        value: DatabaseValue::Uuid(process_value_id),
                    },
                    DatabaseColumn {
                        name: "current_step".to_owned(),
                        value: DatabaseValue::I32(3),
                    },
                    DatabaseColumn {
                        name: "active".to_owned(),
                        value: DatabaseValue::Bool(true),
                    },
                    DatabaseColumn {
                        name: "initial_created_at".to_owned(),
                        value: DatabaseValue::DateTime(initial_created_at),
                    }
                ],
            }],
        }).expect("valid patient-process row should map");

        assert_eq!(result.len(), 1);
        assert_eq!(
            result[0].process_value_id.as_deref(),
            Some("22222222-2222-2222-2222-222222222222")
        );
        assert_eq!(result[0].current_step, Some(3));
        assert_eq!(result[0].active, Some(true));
        assert!(
            result[0].initial_created_at
                .as_ref()
                .and_then(serde_json::Value::as_str)
                .is_some_and(|value| value.starts_with("2024-01-02 03:04:05."))
        );
    }

    #[test]
    fn patient_process_query_uses_a_uuid_and_explicit_schema() {
        let patient_id = "33333333-3333-3333-3333-333333333333".parse().unwrap();
        let query = build_patient_process_query(
            &(ListPatientProcessesRequest { patient_id })
        ).expect("embedded patient-process SQL must exist");

        assert_eq!(query.parameters, vec![DatabaseParameter::new(DatabaseValue::Uuid(patient_id))]);
        assert_eq!(query.columns, vec![
            ResultColumn::new("process_id", DatabaseType::Uuid),
            ResultColumn::new("process_name", DatabaseType::Text),
            ResultColumn::new("process_value_id", DatabaseType::Uuid),
            ResultColumn::new("current_step", DatabaseType::I32),
            ResultColumn::new("active", DatabaseType::Bool),
            ResultColumn::new("initial_created_at", DatabaseType::DateTime),
        ]);

        let normalized_statement = query.statement
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");

        assert!(normalized_statement.contains("SELECT DISTINCT"));
        assert!(normalized_statement.contains(
            "FROM process_values pv INNER JOIN processes p ON p.id = pv.process_id"
        ));
        assert!(normalized_statement.contains("pv.patient_id = @p1"));
        assert!(normalized_statement.contains(
            "NULLIF(LTRIM(RTRIM(CONVERT(varchar(36), p.created_by))), '') IS NOT NULL"
        ));
        assert!(!normalized_statement.contains("ROW_NUMBER()"));
        assert!(!normalized_statement.contains("PARTITION BY"));
        assert!(!normalized_statement.contains("selection_rank"));
    }

    #[test]
    fn maps_process_and_form_rows() {
        let process_id = "11111111-1111-1111-1111-111111111111".parse().unwrap();
        let form_id = "44444444-4444-4444-4444-444444444444".parse().unwrap();
        let result = map_process_forms_result_set(ResultSet {
            rows: vec![DatabaseRow {
                columns: vec![
                    DatabaseColumn {
                        name: "process_id".to_owned(),
                        value: DatabaseValue::Uuid(process_id),
                    },
                    DatabaseColumn {
                        name: "process_name".to_owned(),
                        value: DatabaseValue::Text("Example".to_owned()),
                    },
                    DatabaseColumn {
                        name: "process_active".to_owned(),
                        value: DatabaseValue::Bool(true),
                    },
                    DatabaseColumn {
                        name: "process_value_id".to_owned(),
                        value: DatabaseValue::Null(DatabaseType::Uuid),
                    },
                    DatabaseColumn {
                        name: "current_step".to_owned(),
                        value: DatabaseValue::I32(1),
                    },
                    DatabaseColumn {
                        name: "initial_created_at".to_owned(),
                        value: DatabaseValue::Null(DatabaseType::DateTime),
                    },
                    DatabaseColumn {
                        name: "form_id".to_owned(),
                        value: DatabaseValue::Uuid(form_id),
                    },
                    DatabaseColumn {
                        name: "form_name".to_owned(),
                        value: DatabaseValue::Text("Form".to_owned()),
                    },
                    DatabaseColumn {
                        name: "form_label".to_owned(),
                        value: DatabaseValue::Text("Form label".to_owned()),
                    },
                    DatabaseColumn {
                        name: "form_position".to_owned(),
                        value: DatabaseValue::I32(2),
                    },
                    DatabaseColumn {
                        name: "form_active".to_owned(),
                        value: DatabaseValue::Bool(true),
                    }
                ],
            }],
        })
            .expect("valid process-form result should map")
            .expect("process should exist");

        assert_eq!(result.process_id.as_deref(), Some("11111111-1111-1111-1111-111111111111"));
        assert_eq!(result.current_step, Some(1));
        assert_eq!(result.process_value_id, None);
        assert_eq!(result.forms.as_ref().map(Vec::len), Some(1));
        assert_eq!(result.forms.unwrap()[0].form_name, "Form");
    }

    #[test]
    fn process_forms_query_uses_typed_target_parameters() {
        let process_value_id = "55555555-5555-5555-5555-555555555555".parse().unwrap();
        let query = build_process_forms_query(
            &(GetProcessFormsRequest {
                target: ProcessFormTarget::ProcessValue { process_value_id },
                include_inactive: false,
            })
        ).expect("embedded process-form SQL must exist");

        assert_eq!(
            query.parameters,
            vec![
                DatabaseParameter::new(DatabaseValue::Bool(false)),
                DatabaseParameter::new(DatabaseValue::Uuid(process_value_id)),
                DatabaseParameter::new(DatabaseValue::Bool(false))
            ]
        );
        assert_eq!(query.columns.len(), 11);
        assert!(query.statement.contains("SelectedProcess"));
    }
}
