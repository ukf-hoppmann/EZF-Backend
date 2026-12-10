//! Molgen persistence adapter for the ProcessTracker recursive process-form write port.

use crate::Application::persist_recursive_process_form::{
    PersistRecursiveProcessFormRequest,
    PersistRecursiveProcessFormSource,
};
use crate::Support::read_sql_asset;
use DatabaseContracts::{ DatabaseParameter, DatabaseRequest, DatabaseValue, ExecuteRequest };
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "sql/"]
struct SqlAssets;

const PERSIST_RECURSIVE_PROCESS_FORM: &str = "persist_recursive_process_form.sql";

#[derive(Debug, Default)]
pub(crate) struct MolgenRecursiveFormPersistence;

fn build_execute_request(
    username: &str,
    request: &PersistRecursiveProcessFormRequest
) -> Result<ExecuteRequest, String> {
    let statement = read_sql_asset::<SqlAssets>(PERSIST_RECURSIVE_PROCESS_FORM).ok_or_else(||
        format!("ProcessTracker SQL asset '{PERSIST_RECURSIVE_PROCESS_FORM}' is missing")
    )?;

    let form_json = serde_json
        ::to_string(&request.child_form)
        .map_err(|error| format!("Failed to serialize recursive process form: {error}"))?;

    Ok(ExecuteRequest {
        statement,
        parameters: vec![
            DatabaseParameter::new(DatabaseValue::Text(username.to_owned())),
            DatabaseParameter::new(DatabaseValue::Uuid(request.patient_id)),
            DatabaseParameter::new(DatabaseValue::Uuid(request.process_value_id)),
            DatabaseParameter::new(DatabaseValue::Text(form_json))
        ],
        ..Default::default()
    })
}

fn execute_database(request: ExecuteRequest) -> Result<(), String> {
    PluginContracts::ApiContract::execute_database_statement(
        DatabaseRequest::Execute(request),
        "recursive process-form persistence"
    )
}

impl PersistRecursiveProcessFormSource for MolgenRecursiveFormPersistence {
    fn persist_recursive_process_form(
        &self,
        username: &str,
        request: &PersistRecursiveProcessFormRequest
    ) -> Result<(), String> {
        execute_database(build_execute_request(username, request)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_one_atomic_execute_request() {
        let request = PersistRecursiveProcessFormRequest {
            patient_id: "22222222-2222-2222-2222-222222222222".parse().unwrap(),
            process_value_id: "33333333-3333-3333-3333-333333333333".parse().unwrap(),
            child_form: crate::Entities::form::Form {
                form_id: Some("44444444-4444-4444-4444-444444444444".to_owned()),
                form_name: "Child form".to_owned(),
                parent_form_value_id: Some("55555555-5555-5555-5555-555555555555".to_owned()),
                form_position: 0,
                ..Default::default()
            },
        };

        let execute = build_execute_request("user-1", &request).expect(
            "embedded recursive persistence SQL must exist"
        );

        assert_eq!(execute.parameters.len(), 4);
        assert!(execute.statement.contains("BEGIN TRY"));
        assert!(execute.statement.contains("@FormJson"));
        assert!(execute.statement.contains("form_form_values"));
        assert!(execute.statement.contains("INSERT INTO field_option_attributes"));
        assert!(
            execute.statement.contains(
                "id,\n                        field_option_id,\n                        option_attribute,\n                        active,\n                        created_by"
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
        assert!(execute.statement.contains("OPENJSON(@FieldOptionAttributesJson)"));
        assert!(execute.statement.contains("text_values"));
        assert!(execute.statement.contains("TRY_CONVERT(DATE, @ValueFieldValue, 23)"));
        assert!(!execute.statement.contains("COMMIT TRANSACTION"));
    }
}
