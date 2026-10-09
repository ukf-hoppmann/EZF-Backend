//! Central database-plugin execution boundary for Infrastructure adapters.
//!
//! Database adapters own the business query and result mapping. This module only
//! resolves the database capability exposed by a loaded `DataSource` plugin and
//! forwards the neutral `DatabaseContracts` request to it. No concrete database
//! implementation or plugin name is encoded here.

use PluginAbi;
use serde_json;
use DatabaseContracts::{ DatabaseRequest, DatabaseResponse, ExecutionResult, ResultSet };
use PluginContracts::ApiContract::PluginCancellation;

fn log_request(level: log::LevelFilter, operation: &str, message: &str) {
    match level {
        log::LevelFilter::Error =>
            log::error!(target: crate::LOGGER_TARGET, "DatabaseExecutor {} -> {}", operation, message),
        log::LevelFilter::Warn =>
            log::warn!(target: crate::LOGGER_TARGET, "DatabaseExecutor {} -> {}", operation, message),
        log::LevelFilter::Info =>
            log::info!(target: crate::LOGGER_TARGET, "DatabaseExecutor {} -> {}", operation, message),
        log::LevelFilter::Debug =>
            log::debug!(target: crate::LOGGER_TARGET, "DatabaseExecutor {} -> {}", operation, message),
        log::LevelFilter::Trace =>
            log::trace!(target: crate::LOGGER_TARGET, "DatabaseExecutor {} -> {}", operation, message),
        log::LevelFilter::Off => {}
    }
}

fn ensure_database_plugin_loaded(operation: &str) -> Result<(), String> {
    if PluginHost::Factory::has_database_plugin() {
        return Ok(());
    }

    log_request(
        log::LevelFilter::Info,
        operation,
        "database plugin not loaded; requesting plugin discovery"
    );

    PluginHost::Factory::load_database_plugins().map_err(|error|
        format!("failed to load database plugins for {operation}: {error}")
    )?;

    if PluginHost::Factory::has_database_plugin() {
        log_request(log::LevelFilter::Info, operation, "database plugin is available");
        Ok(())
    } else {
        log_request(log::LevelFilter::Error, operation, "no database data-source plugin is loaded");
        Err(format!("no database data-source plugin is loaded for {operation}"))
    }
}

fn execute_raw(
    request: DatabaseRequest,
    operation: &str,
    cancellation: PluginCancellation
) -> Result<DatabaseResponse, String> {
    ensure_database_plugin_loaded(operation)?;

    let request_kind = match &request {
        DatabaseRequest::Query(_) => "query",
        DatabaseRequest::Execute(_) => "execute",
    };
    // Per-query dispatch is a hot-path diagnostic. Keep it at DEBUG and avoid an eager
    // format!/String allocation for every database call at the normal INFO log level.
    log::debug!(
        target: crate::LOGGER_TARGET,
        "DatabaseExecutor {} -> dispatching {} request",
        operation,
        request_kind
    );

    let result = PluginHost::Factory::with_database_plugin(|plugin| {
        plugin.execute_database(request, &cancellation)
    })?.map_err(|error| error.to_string());

    match &result {
        Ok(DatabaseResponse::Query(result_set)) => {
            log::debug!(
                target: crate::LOGGER_TARGET,
                "DatabaseExecutor {} -> query returned {} rows",
                operation,
                result_set.rows.len()
            );
        }
        Ok(DatabaseResponse::Execute(result)) => {
            log::debug!(
                target: crate::LOGGER_TARGET,
                "DatabaseExecutor {} -> execute affected {} rows",
                operation,
                result.rows_affected
            );
        }
        Err(error) => {
            log_request(
                log::LevelFilter::Error,
                operation,
                &format!("database request failed: {}", error)
            );
        }
    }

    result
}

/// Tests connectivity through the configured database data-source capability.
///
/// The concrete database plugin is deliberately not named here. The host resolves the
/// active `DataSource` plugin and executes a minimal read-only query through the same
/// capability used by production database adapters. A successful connectivity test therefore
/// exercises the real PluginHost -> DataSource path rather than a database-specific shortcut.
pub fn test_connection() -> Result<(), String> {
    let request = DatabaseRequest::Query(DatabaseContracts::QueryRequest {
        statement: "SELECT 1".to_owned(),
        parameters: Vec::new(),
        columns: Vec::new(),
    });

    let result = execute_query(request, "database-connectivity-test")?;
    if result.rows.len() == 1 {
        Ok(())
    } else {
        Err(format!("database connectivity query returned {} rows instead of 1", result.rows.len()))
    }
}

pub fn execute_query(request: DatabaseRequest, operation: &str) -> Result<ResultSet, String> {
    match execute_raw(request, operation, PluginCancellation::uncancelled())? {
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
    match execute_raw(request, operation, PluginCancellation::uncancelled())? {
        DatabaseResponse::Execute(result) => Ok(result),
        DatabaseResponse::Query(_) => {
            Err(format!("database plugin returned a query result for {operation}"))
        }
    }
}

/// ABI callback registered with the plugin host. Domain plugins call this capability instead of
/// importing `Infrastructure` directly. The ABI exchanges JSON bytes only; Rust data structures
/// never cross the dynamic-library boundary.
pub unsafe extern "C" fn execute_database_callback(
    request: PluginAbi::AbiSlice,
    cancellation: PluginAbi::PluginCancellationV2,
    response_out: *mut PluginAbi::AbiBuffer
) -> i32 {
    let result = std::panic::catch_unwind(
        std::panic::AssertUnwindSafe(|| {
            let cancellation = PluginCancellation::from_abi(cancellation);
            if cancellation.is_cancelled() {
                return PluginAbi::PLUGIN_STATUS_CANCELLED;
            }

            if response_out.is_null() {
                return PluginAbi::PLUGIN_STATUS_INVALID_ARGUMENT;
            }

            unsafe {
                *response_out = PluginAbi::AbiBuffer::EMPTY;
            }

            let request_bytes = unsafe { request.to_vec() };
            let Some(request_bytes) = request_bytes else {
                return PluginAbi::PLUGIN_STATUS_INVALID_ARGUMENT;
            };

            let request = match
                serde_json::from_slice::<DatabaseContracts::DatabaseRequest>(&request_bytes)
            {
                Ok(request) => request,
                Err(_) => {
                    return PluginAbi::PLUGIN_STATUS_SERIALIZATION;
                }
            };

            let result = execute_raw(
                request,
                "plugin-host-database-capability",
                cancellation
            ).map_err(|error|
                DatabaseContracts::DatabaseError::new(
                    DatabaseContracts::DatabaseErrorKind::Query,
                    error
                )
            );

            let payload = match serde_json::to_vec(&result) {
                Ok(payload) => payload,
                Err(_) => {
                    return PluginAbi::PLUGIN_STATUS_SERIALIZATION;
                }
            };

            unsafe {
                *response_out = PluginAbi::AbiBuffer::from_vec(payload);
            }
            PluginAbi::PLUGIN_STATUS_OK
        })
    );

    match result {
        Ok(status) => status,
        Err(_) => PluginAbi::PLUGIN_STATUS_PANIC,
    }
}

/// Frees a response buffer allocated by the host database callback.
pub unsafe extern "C" fn free_database_callback_buffer(buffer: PluginAbi::AbiBuffer) {
    unsafe { buffer.free() }
}
