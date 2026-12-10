//! Molgen adapter for the ProcessTracker DatasetImport use case.
//!
//! The legacy DatasetImporter in MolgenDB remains active. This adapter provides
//! the parallel implementation through the neutral DatabaseContracts boundary.

use crate::Application::dataset_import::{ DatasetImportSource, ImportDatasetRequest };
use crate::Support::read_sql_asset;
use DatabaseContracts::{ DatabaseParameter, DatabaseRequest, DatabaseValue, ExecuteRequest };
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "sql/"]
struct SqlAssets;

const PERSIST_DATASET_IMPORT: &str = "datasets_import.sql";

#[derive(Debug, Default)]
pub(crate) struct MolgenDatasetImport;

fn build_execute_request(
    username: &str,
    request: &ImportDatasetRequest
) -> Result<ExecuteRequest, String> {
    let statement = read_sql_asset::<SqlAssets>(PERSIST_DATASET_IMPORT).ok_or_else(||
        format!("ProcessTracker SQL asset '{PERSIST_DATASET_IMPORT}' is missing")
    )?;

    // The shared endpoint contract has already decoded the Base64 JSON payload. Keep
    // validating its domain shape here as this adapter is also exercised independently.
    if !request.dataset.is_object() {
        return Err("Dataset import payload must be a JSON object".to_owned());
    }

    if !request.dataset.get("process").map(serde_json::Value::is_object).unwrap_or(false) {
        return Err("Dataset import payload does not contain a process object".to_owned());
    }

    let dataset_json = serde_json
        ::to_string(&request.dataset)
        .map_err(|error| format!("Dataset import payload could not be serialized: {error}"))?;

    Ok(ExecuteRequest {
        statement,
        parameters: vec![
            DatabaseParameter::new(DatabaseValue::Text(username.to_owned())),
            DatabaseParameter::new(DatabaseValue::Text(dataset_json))
        ],
        ..Default::default()
    })
}

fn execute_database(request: ExecuteRequest) -> Result<u64, String> {
    Ok(
        PluginContracts::ApiContract::execute_database_statement_result(
            DatabaseRequest::Execute(request),
            "dataset import"
        )?.rows_affected
    )
}

impl DatasetImportSource for MolgenDatasetImport {
    fn import_dataset(
        &self,
        username: &str,
        request: &ImportDatasetRequest
    ) -> Result<u64, String> {
        let execute = build_execute_request(username, request)?;
        execute_database(execute)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(data: &str) -> ImportDatasetRequest {
        ImportDatasetRequest {
            dataset: serde_json::from_str(data).expect("test dataset must be JSON"),
            template: false,
        }
    }

    #[test]
    fn builds_one_atomic_execute_request() {
        let execute = build_execute_request(
            "user-1",
            &request(
                r#"{
                    "id": "11111111-1111-1111-1111-111111111111",
                    "first_name": "John",
                    "last_name": "Doe",
                    "primary_hospital_id": "H1",
                    "date_of_birth": "1980-01-01",
                    "sex": "m",
                    "process": {
                        "process_id": "22222222-2222-2222-2222-222222222222",
                        "process_name": "Example",
                        "forms": []
                    }
                }"#
            )
        ).expect("embedded dataset-import SQL must exist");

        assert_eq!(execute.parameters.len(), 2);
        assert!(
            matches!(&execute.parameters[0].value, DatabaseValue::Text(value) if value == "user-1")
        );
        assert!(matches!(&execute.parameters[1].value, DatabaseValue::Text(_)));
        assert!(execute.statement.contains("BEGIN TRY"));
        assert!(execute.statement.contains("OPENJSON"));
        assert!(execute.statement.contains("patients"));
        assert!(execute.statement.contains("process_values"));
        assert!(execute.statement.contains("form_values"));
        assert!(execute.statement.contains("form_form_values"));
        assert!(execute.statement.contains("form_form_fields"));
        assert!(execute.statement.contains("text_values"));
        assert!(execute.statement.contains("boolean_values"));
        assert!(execute.statement.contains("datetime_values"));
        assert!(execute.statement.contains("enum_values"));
        assert!(execute.statement.contains("INSERT INTO field_option_attributes"));
        assert!(
            execute.statement.contains(
                "id,\n                            field_option_id,\n                            option_attribute,\n                            active,\n                            created_by"
            )
        );
        assert!(
            execute.statement.contains(
                "COALESCE(TRY_CONVERT(UNIQUEIDENTIFIER, JSON_VALUE(attribute_item.[value], '$.id')), NEWID())"
            )
        );
        assert!(execute.statement.contains("JSON_VALUE(attribute_item.[value], '$.attribute')"));
        assert!(execute.statement.contains("JSON_VALUE(attribute_item.[value], '$.active')"));
        assert!(execute.statement.contains("$.attributes"));
        assert!(
            execute.statement.contains(
                "DELETE FROM field_option_attributes\n                        WHERE field_option_id = @fieldOptionId;\n                        SET @affectedRows += @@ROWCOUNT;"
            )
        );
        assert!(
            execute.statement.contains("SET @affectedRows += @@ROWCOUNT;\n                    END;")
        );
        assert!(execute.statement.contains("OPENJSON(@fieldOptionAttributesJson)"));
        assert!(execute.statement.contains("active = 0"));
        assert!(execute.statement.contains("@username"));
        assert!(execute.statement.contains("@valueFieldType NOT IN ('FORM', 'UNKNOWN')"));
        assert!(execute.statement.contains("@valueFieldType = 'STR'"));
        assert!(execute.statement.contains("@valueFieldType = 'ENUM'"));
        assert!(execute.statement.contains("@fieldValueJsonType = 1"));
        assert!(execute.statement.contains("'unique_fieldvalue'"));
        assert!(!execute.statement.contains("@fieldValueType = 'FORM'"));
        assert!(!execute.statement.contains("@fieldValueType = 'STR'"));
        assert!(!execute.statement.contains("COMMIT TRANSACTION"));
    }

    #[test]
    fn rejects_non_object_dataset() {
        let result = build_execute_request("user-1", &request("[]"));
        assert!(result.unwrap_err().contains("JSON object"));
    }

    #[test]
    fn rejects_dataset_without_process() {
        let result = build_execute_request("user-1", &request(r#"{"id":"1"}"#));
        assert!(result.unwrap_err().contains("process object"));
    }
}
