//! Database adapter for process-value activation state changes.

use crate::Application::set_process_value_active_state::{
    SetProcessValueActiveStateRequest,
    SetProcessValueActiveStateResult,
    SetProcessValueActiveStateSource,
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
use rust_embed::RustEmbed;
use uuid::Uuid;

#[derive(RustEmbed)]
#[folder = "sql/"]
struct SqlAssets;

const SET_PROCESS_VALUE_ACTIVE_STATE: &str = "set_process_value_active_state.sql";

#[derive(Debug, Default)]
pub(crate) struct MolgenProcessValueActiveStatePersistence;

fn build_query(
    request: &SetProcessValueActiveStateRequest
) -> Result<QueryRequest, String> {
    let statement = read_sql_asset::<SqlAssets>(SET_PROCESS_VALUE_ACTIVE_STATE).ok_or_else(|| {
        format!("ProcessTracker SQL asset '{SET_PROCESS_VALUE_ACTIVE_STATE}' is missing")
    })?;

    Ok(QueryRequest {
        statement,
        parameters: vec![
            DatabaseParameter::new(DatabaseValue::Uuid(request.process_value_id)),
            DatabaseParameter::new(DatabaseValue::Bool(request.active)),
        ],
        columns: vec![
            ResultColumn::new("process_value_id", DatabaseType::Uuid),
            ResultColumn::new("active", DatabaseType::Bool),
        ],
    })
}

fn required_uuid(row: &DatabaseRow, name: &str) -> Result<Uuid, String> {
    match row.get(name) {
        Some(DatabaseValue::Uuid(value)) => Ok(*value),
        Some(DatabaseValue::Null(_)) => Err(format!("process-value column '{name}' is NULL")),
        Some(_) => Err(format!("process-value column '{name}' has an unexpected type")),
        None => Err(format!("process-value column '{name}' is missing")),
    }
}

fn required_bool(row: &DatabaseRow, name: &str) -> Result<bool, String> {
    match row.get(name) {
        Some(DatabaseValue::Bool(value)) => Ok(*value),
        Some(DatabaseValue::Null(_)) => Err(format!("process-value column '{name}' is NULL")),
        Some(_) => Err(format!("process-value column '{name}' has an unexpected type")),
        None => Err(format!("process-value column '{name}' is missing")),
    }
}

fn map_result_set(result_set: ResultSet) -> Result<SetProcessValueActiveStateResult, String> {
    let row = result_set.rows.first().ok_or_else(|| {
        "process-value activation query returned no result row".to_owned()
    })?;

    Ok(SetProcessValueActiveStateResult {
        process_value_id: required_uuid(row, "process_value_id")?,
        active: required_bool(row, "active")?,
    })
}

fn execute_query(request: QueryRequest) -> Result<ResultSet, String> {
    PluginContracts::ApiContract::execute_database_query(
        DatabaseRequest::Query(request),
        "set process-value active state"
    )
}

impl SetProcessValueActiveStateSource for MolgenProcessValueActiveStatePersistence {
    fn set_process_value_active_state(
        &self,
        request: &SetProcessValueActiveStateRequest
    ) -> Result<SetProcessValueActiveStateResult, String> {
        map_result_set(execute_query(build_query(request)?)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_transactional_query_with_only_process_value_id_and_active() {
        let request = SetProcessValueActiveStateRequest {
            process_value_id: Uuid::from_u128(42),
            active: true,
        };

        let query = build_query(&request).expect("the SQL asset must be embedded");

        assert_eq!(query.parameters.len(), 2);
        assert!(matches!(&query.parameters[0].value, DatabaseValue::Uuid(value) if *value == request.process_value_id));
        assert!(matches!(&query.parameters[1].value, DatabaseValue::Bool(true)));
        assert!(query.statement.contains("BEGIN TRANSACTION"));
        assert!(query.statement.contains("ORDER BY pv.created_at DESC, pv.id DESC"));
        assert!(query.statement.contains("WHERE pv.id = @ProcessValueId"));
        assert!(!query.statement.contains("process_instance_id"));
    }

    #[test]
    fn maps_the_actual_activated_process_value_id() {
        let process_value_id = Uuid::from_u128(84);
        let result = map_result_set(ResultSet {
            rows: vec![DatabaseRow {
                columns: vec![
                    DatabaseContracts::DatabaseColumn {
                        name: "process_value_id".to_owned(),
                        value: DatabaseValue::Uuid(process_value_id),
                    },
                    DatabaseContracts::DatabaseColumn {
                        name: "active".to_owned(),
                        value: DatabaseValue::Bool(true),
                    },
                ],
            }],
        }).expect("valid result row should be mapped");

        assert_eq!(result.process_value_id, process_value_id);
        assert!(result.active);
    }
}
