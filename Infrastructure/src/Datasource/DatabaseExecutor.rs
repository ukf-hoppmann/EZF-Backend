//! Central database-plugin execution boundary for Infrastructure adapters.
//!
//! Database adapters must own the business query and result mapping, but they should not each know
//! how the runtime locates, loads, and invokes the concrete database plugin. That runtime concern
//! belongs here at the Infrastructure composition boundary.

use DatabaseContracts::{DatabaseRequest, DatabaseResponse, ExecutionResult, ResultSet};

const DATABASE_PLUGIN: &str = "MolgenDB";

fn execute_raw(request: DatabaseRequest, operation: &str) -> Result<DatabaseResponse, String> {
    let plugin_dir = UseCases::GetPluginDatabaseConfigPath(DATABASE_PLUGIN)
        .to_string_lossy()
        .to_string();

    if !UseCases::Plugin::Factory::load_plugin_if_missing(DATABASE_PLUGIN, &plugin_dir)
        .map_err(|error| error.to_string())?
    {
        return Err(format!("{DATABASE_PLUGIN} plugin is not loaded for {operation}"));
    }

    UseCases::Plugin::Factory::with_plugin_by_name(DATABASE_PLUGIN, |plugin| {
        plugin.execute_database(request)
    })
    .ok_or_else(|| format!("{DATABASE_PLUGIN} plugin is not loaded for {operation}"))?
    .map_err(|error| error.to_string())
}

pub fn execute_query(
    request: DatabaseRequest,
    operation: &str,
) -> Result<ResultSet, String> {
    match execute_raw(request, operation)? {
        DatabaseResponse::Query(result_set) => Ok(result_set),
        DatabaseResponse::Execute(_) => {
            Err(format!("{DATABASE_PLUGIN} returned an execution result for {operation}"))
        }
    }
}

pub fn execute_statement(
    request: DatabaseRequest,
    operation: &str,
) -> Result<(), String> {
    execute_statement_result(request, operation).map(|_| ())
}

pub fn execute_statement_result(
    request: DatabaseRequest,
    operation: &str,
) -> Result<ExecutionResult, String> {
    match execute_raw(request, operation)? {
        DatabaseResponse::Execute(result) => Ok(result),
        DatabaseResponse::Query(_) => {
            Err(format!("{DATABASE_PLUGIN} returned a query result for {operation}"))
        }
    }
}
