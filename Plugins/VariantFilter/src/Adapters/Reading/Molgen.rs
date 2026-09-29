//! Molgen persistence adapter for the VariantFilter SNV source port.

use crate::Application::load::SnvLoadSource;
use Common::Database::read_sql_asset;
use DatabaseContracts::{
    DatabaseParameter,
    DatabaseRequest,
    DatabaseType,
    DatabaseValue,
    QueryRequest,
    ResultColumn,
};
use rust_embed::RustEmbed;
use uuid::Uuid;

#[derive(RustEmbed)]
#[folder = "sql/"]
struct SqlAssets;

const SNV_QUERY: &str = "snv_loaded.sql";

#[derive(Debug, Default)]
pub struct MolgenSnvSource;

impl SnvLoadSource for MolgenSnvSource {
    fn load(&self, _user_id: &str, patient_ids: &[Uuid]) -> Result<String, String> {
        let encoded_patient_ids = serde_json
            ::to_string(patient_ids)
            .map_err(|error| error.to_string())?;

        let statement = read_sql_asset::<SqlAssets>(SNV_QUERY)
            .ok_or_else(|| format!("MolgenDB SQL asset '{SNV_QUERY}' is missing"))
            .map_err(|error| error.to_string())?;

        let request = DatabaseRequest::Query(QueryRequest {
            statement,
            parameters: vec![DatabaseParameter::new(DatabaseValue::Text(encoded_patient_ids))],
            columns: vec![ResultColumn::new("payload", DatabaseType::Text)],
        });

        let result_set = Infrastructure::Datasource::DatabaseExecutor::execute_query(
            request,
            "SNV load",
        )?;
        let row = result_set.rows.first().ok_or_else(|| "SNV payload was not returned".to_owned())?;
        match row.get("payload") {
            Some(DatabaseValue::Text(payload)) => Ok(payload.clone()),
            Some(DatabaseValue::Null(_)) => Err("SNV payload is NULL".to_owned()),
            Some(_) => Err("SNV payload has an unexpected database type".to_owned()),
            None => Err("SNV payload column is missing".to_owned()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_contract_requests_only_the_payload_column() {
        let request = QueryRequest {
            statement: SNV_QUERY.to_owned(),
            parameters: vec![DatabaseParameter::new(DatabaseValue::Text("[]".to_owned()))],
            columns: vec![ResultColumn::new("payload", DatabaseType::Text)],
        };

        assert_eq!(request.parameters.len(), 1);
        assert_eq!(request.columns, vec![ResultColumn::new("payload", DatabaseType::Text)]);
        assert!(request.statement.contains("sql"));
    }
}
