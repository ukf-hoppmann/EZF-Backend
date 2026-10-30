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
use PluginHost::PluginHostInstance::PluginHostInstance;

/// Discriminates a Result envelope without constructing a successful DatabaseResponse. IgnoredAny
/// traverses the success JSON to validate its syntax but does not allocate rows/columns/values.
#[allow(dead_code)]
#[derive(serde::Deserialize)]
enum DatabaseResponseEnvelope {
    Ok(serde::de::IgnoredAny),
    Err(DatabaseContracts::DatabaseError),
}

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

fn execute_raw(
    plugin_host: &PluginHostInstance,
    request: DatabaseRequest,
    operation: &str,
    cancellation: PluginCancellation
) -> Result<DatabaseResponse, String> {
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

    // Resolve the cached DataSource selection only once. A separate availability check would
    // acquire the manager lock again immediately before this lookup without adding information.
    let result = match
        plugin_host.with_database_plugin(|plugin| {
            plugin.execute_database(request, &cancellation)
        })
    {
        Ok(result) => result.map_err(|error| error.to_string()),
        Err(error) if error == "no database data-source plugin is loaded" => {
            log_request(
                log::LevelFilter::Error,
                operation,
                "database data-source plugin is not loaded; startup readiness should have rejected this state"
            );
            Err(format!("no database data-source plugin is loaded for {operation}"))
        }
        Err(error) => Err(error),
    };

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
pub fn test_connection_with_host(plugin_host: &PluginHostInstance) -> Result<(), String> {
    let request = DatabaseRequest::Query(DatabaseContracts::QueryRequest {
        statement: "SELECT 1".to_owned(),
        parameters: Vec::new(),
        columns: Vec::new(),
    });

    let result = execute_query_with_host(plugin_host, request, "database-connectivity-test")?;
    if result.rows.len() == 1 {
        Ok(())
    } else {
        Err(format!("database connectivity query returned {} rows instead of 1", result.rows.len()))
    }
}

pub fn execute_query_with_host(
    plugin_host: &PluginHostInstance,
    request: DatabaseRequest,
    operation: &str
) -> Result<ResultSet, String> {
    match execute_raw(plugin_host, request, operation, PluginCancellation::uncancelled())? {
        DatabaseResponse::Query(result_set) => Ok(result_set),
        DatabaseResponse::Execute(_) =>
            Err(format!("database plugin returned an execution result for {operation}")),
    }
}

pub fn execute_statement_with_host(
    plugin_host: &PluginHostInstance,
    request: DatabaseRequest,
    operation: &str
) -> Result<(), String> {
    execute_statement_result_with_host(plugin_host, request, operation).map(|_| ())
}

pub fn execute_statement_result_with_host(
    plugin_host: &PluginHostInstance,
    request: DatabaseRequest,
    operation: &str
) -> Result<ExecutionResult, String> {
    match execute_raw(plugin_host, request, operation, PluginCancellation::uncancelled())? {
        DatabaseResponse::Execute(result) => Ok(result),
        DatabaseResponse::Query(_) =>
            Err(format!("database plugin returned a query result for {operation}")),
    }
}

/// Compatibility helpers for tests and older adapters. Production BackendSrv paths use the
/// explicit `*_with_host` variants and never resolve a process-global Factory instance.
#[deprecated(note = "pass PluginHostInstance explicitly to test_connection_with_host")]
pub fn test_connection() -> Result<(), String> {
    #[allow(deprecated)]
    let host = PluginHost::Factory::shared_instance();
    test_connection_with_host(&host)
}

#[deprecated(note = "pass PluginHostInstance explicitly to execute_query_with_host")]
pub fn execute_query(request: DatabaseRequest, operation: &str) -> Result<ResultSet, String> {
    #[allow(deprecated)]
    let host = PluginHost::Factory::shared_instance();
    execute_query_with_host(&host, request, operation)
}

#[deprecated(note = "pass PluginHostInstance explicitly to execute_statement_with_host")]
pub fn execute_statement(request: DatabaseRequest, operation: &str) -> Result<(), String> {
    #[allow(deprecated)]
    let host = PluginHost::Factory::shared_instance();
    execute_statement_with_host(&host, request, operation)
}

#[deprecated(note = "pass PluginHostInstance explicitly to execute_statement_result_with_host")]
pub fn execute_statement_result(
    request: DatabaseRequest,
    operation: &str
) -> Result<ExecutionResult, String> {
    #[allow(deprecated)]
    let host = PluginHost::Factory::shared_instance();
    execute_statement_result_with_host(&host, request, operation)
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

            // Keep the established early rejection for malformed requests, but forward the
            // original bytes instead of decoding and re-encoding DatabaseRequest on the host.
            let parsed_request = match
                serde_json::from_slice::<DatabaseContracts::DatabaseRequest>(&request_bytes)
            {
                Ok(request) => request,
                Err(_) => {
                    return PluginAbi::PLUGIN_STATUS_SERIALIZATION;
                }
            };
            let request_kind = match parsed_request {
                DatabaseContracts::DatabaseRequest::Query(_) => "query",
                DatabaseContracts::DatabaseRequest::Execute(_) => "execute",
            };
            log::debug!(
                target: crate::LOGGER_TARGET,
                "DatabaseExecutor plugin-host-database-capability -> dispatching {} request",
                request_kind
            );

            let payload_result: Result<Vec<u8>, String> = match
                PluginHost::PluginHostInstance::execute_database_raw_current(
                    request_bytes,
                    cancellation.as_abi()
                )
            {
                Ok(response_bytes) =>
                    match serde_json::from_slice::<DatabaseResponseEnvelope>(&response_bytes) {
                        // A successful response is syntax-checked without materializing the potentially
                        // large row/column tree, then forwarded byte-for-byte.
                        Ok(DatabaseResponseEnvelope::Ok(_)) => {
                            log::debug!(
                            target: crate::LOGGER_TARGET,
                            "DatabaseExecutor plugin-host-database-capability -> {} request succeeded",
                            request_kind
                        );
                            Ok(response_bytes)
                        }
                        // Match the former typed bridge: DataSource errors are surfaced as Query errors
                        // with the established context prefix.
                        Ok(DatabaseResponseEnvelope::Err(error)) => {
                            let message = format!(
                                "plugin database operation failed: {}",
                                error.message
                            );
                            log_request(
                                log::LevelFilter::Error,
                                "plugin-host-database-capability",
                                &format!("database request failed: {message}")
                            );
                            serde_json
                                ::to_vec(
                                    &Result::<
                                        DatabaseResponse,
                                        DatabaseContracts::DatabaseError
                                    >::Err(
                                        DatabaseContracts::DatabaseError::new(
                                            DatabaseContracts::DatabaseErrorKind::Query,
                                            message
                                        )
                                    )
                                )
                                .map_err(|error| error.to_string())
                        }
                        Err(error) => {
                            let message = format!("failed to decode plugin response: {error}");
                            log_request(
                                log::LevelFilter::Error,
                                "plugin-host-database-capability",
                                &format!("database request failed: {message}")
                            );
                            serde_json
                                ::to_vec(
                                    &Result::<
                                        DatabaseResponse,
                                        DatabaseContracts::DatabaseError
                                    >::Err(
                                        DatabaseContracts::DatabaseError::new(
                                            DatabaseContracts::DatabaseErrorKind::Query,
                                            message
                                        )
                                    )
                                )
                                .map_err(|error| error.to_string())
                        }
                    }
                Err(error) => {
                    // Preserve the old operation-specific diagnostic for a missing DataSource.
                    let message = if error.message == "no database data-source plugin is loaded" {
                        "no database data-source plugin is loaded for plugin-host-database-capability".to_owned()
                    } else {
                        error.message
                    };
                    log_request(
                        log::LevelFilter::Error,
                        "plugin-host-database-capability",
                        &format!("database request failed: {message}")
                    );
                    serde_json
                        ::to_vec(
                            &Result::<DatabaseResponse, DatabaseContracts::DatabaseError>::Err(
                                DatabaseContracts::DatabaseError::new(
                                    DatabaseContracts::DatabaseErrorKind::Query,
                                    message
                                )
                            )
                        )
                        .map_err(|error| error.to_string())
                }
            };
            let payload = match payload_result {
                Ok(payload) if !payload.is_empty() => payload,
                _ => {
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

#[cfg(test)]
mod tests {
    use super::*;
    use DatabaseContracts::{ DatabaseError, DatabaseErrorKind };

    #[test]
    fn response_envelope_accepts_success_without_materializing_database_response() {
        let response: Result<DatabaseResponse, DatabaseError> = Ok(
            DatabaseResponse::Query(ResultSet::default())
        );
        let bytes = serde_json::to_vec(&response).expect("success response must serialize");
        assert!(
            matches!(
                serde_json::from_slice::<DatabaseResponseEnvelope>(&bytes),
                Ok(DatabaseResponseEnvelope::Ok(_))
            )
        );
    }

    #[test]
    fn response_envelope_preserves_database_error_for_normalization() {
        let expected = DatabaseError::new(DatabaseErrorKind::Connection, "database unavailable");
        let response: Result<DatabaseResponse, DatabaseError> = Err(expected.clone());
        let bytes = serde_json::to_vec(&response).expect("error response must serialize");

        match
            serde_json
                ::from_slice::<DatabaseResponseEnvelope>(&bytes)
                .expect("error response envelope must deserialize")
        {
            DatabaseResponseEnvelope::Err(actual) => assert_eq!(actual, expected),
            DatabaseResponseEnvelope::Ok(_) => panic!("error response must remain an Err variant"),
        }
    }
}
