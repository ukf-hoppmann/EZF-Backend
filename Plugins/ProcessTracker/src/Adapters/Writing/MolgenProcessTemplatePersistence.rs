//! Molgen persistence adapter for the ProcessTracker process-template write port.

use crate::Application::persist_process_template::{
    PersistProcessTemplateRequest,
    PersistProcessTemplateSource,
};
use Common::Database::read_sql_asset;
use DatabaseContracts::{
    DatabaseParameter,
    DatabaseRequest,
    DatabaseResponse,
    DatabaseValue,
    ExecuteRequest,
};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "sql/"]
struct SqlAssets;

const DATABASE_PLUGIN: &str = "MolgenDB";
const PERSIST_PROCESS_TEMPLATE: &str = "persist_process_template.sql";

#[derive(Debug, Default)]
pub(crate) struct MolgenProcessTemplatePersistence;

fn build_execute_request(
    username: &str,
    request: &PersistProcessTemplateRequest
) -> Result<ExecuteRequest, String> {
    let statement = read_sql_asset::<SqlAssets>(PERSIST_PROCESS_TEMPLATE).ok_or_else(||
        format!(
            "ProcessTracker SQL asset '{PERSIST_PROCESS_TEMPLATE}' is missing"
        )
    )?;

    let templates_json = serde_json::to_string(&request.templates).map_err(|error|
        format!("Failed to serialize process templates: {error}")
    )?;

    Ok(ExecuteRequest {
        statement,
        parameters: vec![
            DatabaseParameter::new(DatabaseValue::Text(username.to_owned())),
            DatabaseParameter::new(DatabaseValue::Text(templates_json)),
        ],
        ..Default::default()
    })
}

fn execute_database(request: ExecuteRequest) -> Result<(), String> {
    let plugin_dir = UseCases::GetPluginDatabaseConfigPath(DATABASE_PLUGIN)
        .to_string_lossy()
        .to_string();
    UseCases::Plugin::Factory::load_plugin_if_missing(DATABASE_PLUGIN, &plugin_dir)
        .map_err(|error| error.to_string())?;

    let response = UseCases::Plugin::Factory::with_plugin_by_name(DATABASE_PLUGIN, |plugin| {
        plugin.execute_database(DatabaseRequest::Execute(request))
    })
        .ok_or_else(|| "MolgenDB plugin is not loaded".to_owned())?
        .map_err(|error| error.to_string())?;

    match response {
        DatabaseResponse::Execute(_) => Ok(()),
        DatabaseResponse::Query(_) => Err(
            "MolgenDB returned a query result for a process-template execute request".to_owned()
        ),
    }
}

impl PersistProcessTemplateSource for MolgenProcessTemplatePersistence {
    fn persist_process_template(
        &self,
        username: &str,
        request: &PersistProcessTemplateRequest
    ) -> Result<(), String> {
        execute_database(build_execute_request(username, request)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_one_atomic_execute_request() {
        let request = PersistProcessTemplateRequest {
            templates: vec![Entities::Data::ProcessCore::Process {
                process_id: Some("11111111-1111-1111-1111-111111111111".to_owned()),
                process_name: "Example".to_owned(),
                ..Default::default()
            }],
        };

        let execute = build_execute_request("user-1", &request).expect(
            "embedded persistence SQL must exist"
        );

        assert_eq!(execute.parameters.len(), 2);
        assert!(execute.statement.contains("BEGIN TRY"));
        assert!(execute.statement.contains("OPENJSON"));
        assert!(execute.statement.contains("processes"));
        assert!(execute.statement.contains("forms"));
        assert!(execute.statement.contains("form_form_fields"));
        assert!(!execute.statement.contains("CREATE PROCEDURE"));
        assert!(!execute.statement.contains("sp_executesql"));
        assert!(!execute.statement.contains("COMMIT TRANSACTION"));
    }
}
