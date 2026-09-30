//! Central database-plugin execution boundary for Infrastructure adapters.
//!
//! Database adapters own the business query and result mapping. This module only
//! resolves the database capability exposed by a loaded `DataSource` plugin and
//! forwards the neutral `DatabaseContracts` request to it. No concrete database
//! implementation or plugin name is encoded here.

use DatabaseContracts::{ DatabaseRequest, DatabaseResponse, ExecutionResult, ResultSet };
fn ensure_database_plugin_loaded(operation: &str) -> Result<(), String> {
    if UseCases::Plugin::Factory::has_database_plugin() {
        return Ok(());
    }

    UseCases::Plugin::Factory
        ::load_database_plugins()
        .map_err(|error| format!("failed to load database plugins for {operation}: {error}"))?;

    if UseCases::Plugin::Factory::has_database_plugin() {
        Ok(())
    } else {
        Err(format!("no database data-source plugin is loaded for {operation}"))
    }
}

fn execute_raw(request: DatabaseRequest, operation: &str) -> Result<DatabaseResponse, String> {
    ensure_database_plugin_loaded(operation)?;

    UseCases::Plugin::Factory
        ::with_database_plugin(|plugin| { plugin.execute_database(request) })?
        .map_err(|error| error.to_string())
}

pub fn execute_query(request: DatabaseRequest, operation: &str) -> Result<ResultSet, String> {
    match execute_raw(request, operation)? {
        DatabaseResponse::Query(result_set) => Ok(result_set),
        DatabaseResponse::Execute(_) => {
            Err(format!("database plugin returned an execution result for {operation}"))
        }
    }
}

pub fn execute_statement(request: DatabaseRequest, operation: &str) -> Result<(), String> {
    execute_statement_result(request, operation).map(|_| ())
}

pub fn execute_statement_result(
    request: DatabaseRequest,
    operation: &str
) -> Result<ExecutionResult, String> {
    match execute_raw(request, operation)? {
        DatabaseResponse::Execute(result) => Ok(result),
        DatabaseResponse::Query(_) => {
            Err(format!("database plugin returned a query result for {operation}"))
        }
    }
}


/// ABI callback registered with the plugin host. Domain plugins call this capability instead of
/// importing `Infrastructure` directly.
#[allow(improper_ctypes_definitions)]
pub unsafe extern "C" fn execute_database_callback(
    request: *const DatabaseContracts::DatabaseRequest,
) -> *mut UseCases::Plugin::ApiContract::PluginDatabaseResponse {
    if request.is_null() {
        let response = UseCases::Plugin::ApiContract::PluginDatabaseResponse::new(Err(
            DatabaseContracts::DatabaseError::new(
                DatabaseContracts::DatabaseErrorKind::InvalidRequest,
                "host database callback received a null request",
            )
        ));
        return Box::into_raw(Box::new(response));
    }

    let request = unsafe { (*request).clone() };
    let result = execute_raw(request, "plugin-host-database-capability")
        .map_err(|error| DatabaseContracts::DatabaseError::new(
            DatabaseContracts::DatabaseErrorKind::Query,
            error,
        ));

    Box::into_raw(Box::new(
        UseCases::Plugin::ApiContract::PluginDatabaseResponse::new(result)
    ))
}
