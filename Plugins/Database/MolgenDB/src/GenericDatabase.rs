//! Domain-neutral database execution for the MolgenDB plugin.
//!
//! MSSQL connection management is intentionally local to this plugin. Only the neutral
//! `DatabaseContracts` request/response model crosses the plugin boundary.

use crate::database::{ Config, MssqlConnector };
use DatabaseContracts::{
    DatabaseColumn,
    DatabaseError,
    DatabaseErrorKind,
    DatabaseParameter,
    DatabaseRequest,
    DatabaseResponse,
    DatabaseRow,
    DatabaseType,
    DatabaseValue,
    ExecutionResult,
    QueryRequest,
    ResultSet,
};
use PluginContracts::ApiContract::PluginCancellation;
use std::sync::OnceLock;
use std::time::Instant;
use uuid::Uuid;
use welds::{ Client, TransactStart };
use welds::connections::Param;

fn db_timing_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        std::env
            ::var("EZF_DB_TIMING")
            .map(|value| matches!(value.trim(), "1" | "true" | "yes" | "on"))
            .unwrap_or(false)
    })
}

fn log_sql(level: log::LevelFilter, operation: &str, statement: &str) {
    if level == log::LevelFilter::Debug {
        log::debug!(target: "MolgenDB", "MolgenDB {} -> SQL: {}", operation, statement);
    } else {
        log::info!(target: "MolgenDB", "MolgenDB {} -> SQL: {}", operation, statement);
    }
}

fn log_request_started(
    kind: &str,
    statement: &str,
    parameter_count: usize,
    column_count: Option<usize>
) {
    let columns = column_count.map(|count| count.to_string()).unwrap_or_else(|| "-".to_string());

    log::info!(
        target: "MolgenDB",
        "MolgenDB database {} started -> parameters: {}, columns: {}",
        kind,
        parameter_count,
        columns
    );

    // SQL text is deliberately kept at DEBUG level. Parameter values are never logged.
    log_sql(log::LevelFilter::Debug, kind, statement);
}

fn log_request_finished(kind: &str, duration: &std::time::Duration, detail: &str) {
    log::info!(
        target: "MolgenDB",
        "MolgenDB database {} completed in {} ms -> {}",
        kind,
        duration.as_millis(),
        detail
    );
}

fn log_request_failed(kind: &str, duration: &std::time::Duration, error: &DatabaseError) {
    log::error!(
        target: "MolgenDB",
        "MolgenDB database {} failed after {} ms -> {:?}: {}",
        kind,
        duration.as_millis(),
        error.kind,
        error.message
    );
}

fn database_error(kind: DatabaseErrorKind, error: impl std::fmt::Display) -> DatabaseError {
    DatabaseError::new(kind, error.to_string())
}

fn bind_parameter(parameter: &DatabaseParameter) -> Box<dyn Param + Sync> {
    match &parameter.value {
        DatabaseValue::Null(DatabaseType::Bool) => Box::new(Option::<bool>::None),
        DatabaseValue::Null(DatabaseType::I16) => Box::new(Option::<i16>::None),
        DatabaseValue::Null(DatabaseType::I32) => Box::new(Option::<i32>::None),
        DatabaseValue::Null(DatabaseType::I64) => Box::new(Option::<i64>::None),
        DatabaseValue::Null(DatabaseType::F32) => Box::new(Option::<f32>::None),
        DatabaseValue::Null(DatabaseType::F64) => Box::new(Option::<f64>::None),
        DatabaseValue::Null(DatabaseType::Text) => Box::new(Option::<String>::None),
        DatabaseValue::Null(DatabaseType::Bytes) => Box::new(Option::<Vec<u8>>::None),
        DatabaseValue::Null(DatabaseType::Uuid) => Box::new(Option::<Uuid>::None),
        DatabaseValue::Null(DatabaseType::Date) => Box::new(Option::<chrono::NaiveDate>::None),
        DatabaseValue::Null(DatabaseType::Time) => Box::new(Option::<chrono::NaiveTime>::None),
        DatabaseValue::Null(DatabaseType::DateTime) => {
            Box::new(Option::<chrono::NaiveDateTime>::None)
        }
        DatabaseValue::Bool(value) => Box::new(*value),
        DatabaseValue::I16(value) => Box::new(*value),
        DatabaseValue::I32(value) => Box::new(*value),
        DatabaseValue::I64(value) => Box::new(*value),
        DatabaseValue::F32(value) => Box::new(*value),
        DatabaseValue::F64(value) => Box::new(*value),
        DatabaseValue::Text(value) => Box::new(value.clone()),
        DatabaseValue::Bytes(value) => Box::new(value.clone()),
        DatabaseValue::Uuid(value) => Box::new(*value),
        DatabaseValue::Date(value) => Box::new(*value),
        DatabaseValue::Time(value) => Box::new(*value),
        DatabaseValue::DateTime(value) => Box::new(*value),
    }
}

fn decode_value(
    row: &welds::connections::Row,
    name: &str,
    data_type: DatabaseType
) -> Result<DatabaseValue, DatabaseError> {
    macro_rules! decode {
        ($rust_type:ty, $variant:ident) => {
        {
            row.get::<Option<$rust_type>>(name)
                .map(|value| value.map(DatabaseValue::$variant).unwrap_or(DatabaseValue::Null(data_type)))
                .map_err(|error| database_error(DatabaseErrorKind::Decode, error))
        }
        };
    }

    match data_type {
        DatabaseType::Bool => decode!(bool, Bool),
        DatabaseType::I16 => decode!(i16, I16),
        DatabaseType::I32 => decode!(i32, I32),
        DatabaseType::I64 => decode!(i64, I64),
        DatabaseType::F32 => decode!(f32, F32),
        DatabaseType::F64 => decode!(f64, F64),
        DatabaseType::Text => decode!(String, Text),
        DatabaseType::Bytes => decode!(Vec<u8>, Bytes),
        DatabaseType::Uuid => decode!(uuid::Uuid, Uuid),
        DatabaseType::Date => decode!(chrono::NaiveDate, Date),
        DatabaseType::Time => decode!(chrono::NaiveTime, Time),
        DatabaseType::DateTime => decode!(chrono::NaiveDateTime, DateTime),
    }
}

async fn query(
    connector: &welds::connections::mssql::MssqlClient,
    request: QueryRequest
) -> Result<DatabaseResponse, DatabaseError> {
    if request.statement.trim().is_empty() {
        return Err(
            DatabaseError::new(
                DatabaseErrorKind::InvalidRequest,
                "database query statement must not be empty"
            )
        );
    }

    let started = Instant::now();
    log_request_started(
        "Query",
        &request.statement,
        request.parameters.len(),
        Some(request.columns.len())
    );

    let bind_started = Instant::now();
    let bound: Vec<Box<dyn Param + Sync>> = request.parameters.iter().map(bind_parameter).collect();
    let parameters: Vec<&(dyn Param + Sync)> = bound.iter().map(Box::as_ref).collect();
    let bind_duration = bind_started.elapsed();

    let begin_started = Instant::now();
    let transaction = match connector.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            let error = database_error(DatabaseErrorKind::Connection, error);
            if db_timing_enabled() {
                log::info!(target: "MolgenDB_TIMING", "DB_QUERY_TIMING operation=Query outcome=begin_error bind_us={} begin_us={} total_us={}", bind_duration.as_micros(), begin_started.elapsed().as_micros(), started.elapsed().as_micros());
            }
            log_request_failed("Query", &started.elapsed(), &error);
            return Err(error);
        }
    };
    let begin_duration = begin_started.elapsed();

    let sql_started = Instant::now();
    let rows = transaction
        .fetch_rows(&request.statement, &parameters).await
        .map_err(|error| database_error(DatabaseErrorKind::Query, error));
    let sql_duration = sql_started.elapsed();

    match rows {
        Ok(rows) => {
            let row_count_raw = rows.len();
            let decode_started = Instant::now();
            let decoded = (|| {
                let mut decoded_rows = Vec::with_capacity(rows.len());
                for row in rows {
                    let mut columns = Vec::with_capacity(request.columns.len());
                    for requested in &request.columns {
                        columns.push(DatabaseColumn {
                            name: requested.name.clone(),
                            value: decode_value(&row, &requested.name, requested.data_type)?,
                        });
                    }
                    decoded_rows.push(DatabaseRow { columns });
                }
                Ok::<_, DatabaseError>(decoded_rows)
            })();
            let decode_duration = decode_started.elapsed();
            let decoded_rows = match decoded {
                Ok(rows) => rows,
                Err(error) => {
                    let rollback_started = Instant::now();
                    let _ = transaction.rollback().await;
                    if db_timing_enabled() {
                        log::info!(target: "MolgenDB_TIMING", "DB_QUERY_TIMING operation=Query outcome=decode_error bind_us={} begin_us={} sql_us={} decode_us={} rollback_us={} transaction_us={} total_us={}", bind_duration.as_micros(), begin_duration.as_micros(), sql_duration.as_micros(), decode_duration.as_micros(), rollback_started.elapsed().as_micros(), begin_started.elapsed().as_micros(), started.elapsed().as_micros());
                    }
                    log_request_failed("Query", &started.elapsed(), &error);
                    return Err(error);
                }
            };

            let commit_started = Instant::now();
            if let Err(error) = transaction.commit().await {
                let commit_duration = commit_started.elapsed();
                let error = database_error(DatabaseErrorKind::Query, error);
                if db_timing_enabled() {
                    log::info!(target: "MolgenDB_TIMING", "DB_QUERY_TIMING operation=Query outcome=commit_error bind_us={} begin_us={} sql_us={} decode_us={} commit_us={} transaction_us={} total_us={}", bind_duration.as_micros(), begin_duration.as_micros(), sql_duration.as_micros(), decode_duration.as_micros(), commit_duration.as_micros(), begin_started.elapsed().as_micros(), started.elapsed().as_micros());
                }
                log_request_failed("Query", &started.elapsed(), &error);
                return Err(error);
            }
            let commit_duration = commit_started.elapsed();
            let row_count = decoded_rows.len().to_string();
            if db_timing_enabled() {
                log::info!(target: "MolgenDB_TIMING", "DB_QUERY_TIMING operation=Query outcome=ok bind_us={} begin_us={} sql_us={} decode_us={} commit_us={} transaction_us={} total_us={} rows={}", bind_duration.as_micros(), begin_duration.as_micros(), sql_duration.as_micros(), decode_duration.as_micros(), commit_duration.as_micros(), begin_started.elapsed().as_micros(), started.elapsed().as_micros(), row_count_raw);
            }
            log_request_finished("Query", &started.elapsed(), &format!("rows: {}", row_count));
            Ok(DatabaseResponse::Query(ResultSet { rows: decoded_rows }))
        }
        Err(error) => {
            let rollback_started = Instant::now();
            let _ = transaction.rollback().await;
            if db_timing_enabled() {
                log::info!(target: "MolgenDB_TIMING", "DB_QUERY_TIMING operation=Query outcome=sql_error bind_us={} begin_us={} sql_us={} rollback_us={} transaction_us={} total_us={}", bind_duration.as_micros(), begin_duration.as_micros(), sql_duration.as_micros(), rollback_started.elapsed().as_micros(), begin_started.elapsed().as_micros(), started.elapsed().as_micros());
            }
            log_request_failed("Query", &started.elapsed(), &error);
            Err(error)
        }
    }
}

async fn execute_statement(
    connector: &welds::connections::mssql::MssqlClient,
    request: DatabaseContracts::ExecuteRequest
) -> Result<DatabaseResponse, DatabaseError> {
    if request.statement.trim().is_empty() {
        return Err(
            DatabaseError::new(
                DatabaseErrorKind::InvalidRequest,
                "database execute statement must not be empty"
            )
        );
    }

    let started = Instant::now();
    log_request_started("Execute", &request.statement, request.parameters.len(), None);

    let bind_started = Instant::now();
    let bound: Vec<Box<dyn Param + Sync>> = request.parameters.iter().map(bind_parameter).collect();
    let parameters: Vec<&(dyn Param + Sync)> = bound.iter().map(Box::as_ref).collect();
    let bind_duration = bind_started.elapsed();

    let begin_started = Instant::now();
    let transaction = match connector.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            let error = database_error(DatabaseErrorKind::Connection, error);
            if db_timing_enabled() {
                log::info!(target: "MolgenDB_TIMING", "DB_QUERY_TIMING operation=Execute outcome=begin_error bind_us={} begin_us={} total_us={}", bind_duration.as_micros(), begin_started.elapsed().as_micros(), started.elapsed().as_micros());
            }
            log_request_failed("Execute", &started.elapsed(), &error);
            return Err(error);
        }
    };
    let begin_duration = begin_started.elapsed();

    let sql_started = Instant::now();
    let result = transaction
        .execute(&request.statement, &parameters).await
        .map_err(|error| database_error(DatabaseErrorKind::Query, error));
    let sql_duration = sql_started.elapsed();

    match result {
        Ok(result) => {
            let rows_affected = result.rows_affected();
            let commit_started = Instant::now();
            if let Err(error) = transaction.commit().await {
                let commit_duration = commit_started.elapsed();
                let error = database_error(DatabaseErrorKind::Query, error);
                if db_timing_enabled() {
                    log::info!(target: "MolgenDB_TIMING", "DB_QUERY_TIMING operation=Execute outcome=commit_error bind_us={} begin_us={} sql_us={} commit_us={} transaction_us={} total_us={}", bind_duration.as_micros(), begin_duration.as_micros(), sql_duration.as_micros(), commit_duration.as_micros(), begin_started.elapsed().as_micros(), started.elapsed().as_micros());
                }
                log_request_failed("Execute", &started.elapsed(), &error);
                return Err(error);
            }
            let commit_duration = commit_started.elapsed();
            if db_timing_enabled() {
                log::info!(target: "MolgenDB_TIMING", "DB_QUERY_TIMING operation=Execute outcome=ok bind_us={} begin_us={} sql_us={} commit_us={} transaction_us={} total_us={} rows_affected={}", bind_duration.as_micros(), begin_duration.as_micros(), sql_duration.as_micros(), commit_duration.as_micros(), begin_started.elapsed().as_micros(), started.elapsed().as_micros(), rows_affected);
            }
            log_request_finished(
                "Execute",
                &started.elapsed(),
                &format!("rows affected: {}", rows_affected)
            );
            Ok(DatabaseResponse::Execute(ExecutionResult { rows_affected }))
        }
        Err(error) => {
            let rollback_started = Instant::now();
            let _ = transaction.rollback().await;
            if db_timing_enabled() {
                log::info!(target: "MolgenDB_TIMING", "DB_QUERY_TIMING operation=Execute outcome=sql_error bind_us={} begin_us={} sql_us={} rollback_us={} transaction_us={} total_us={}", bind_duration.as_micros(), begin_duration.as_micros(), sql_duration.as_micros(), rollback_started.elapsed().as_micros(), begin_started.elapsed().as_micros(), started.elapsed().as_micros());
            }
            log_request_failed("Execute", &started.elapsed(), &error);
            Err(error)
        }
    }
}

async fn wait_for_cancellation(cancellation: PluginCancellation) {
    loop {
        if cancellation.is_cancelled() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
}

pub(crate) fn execute(
    config: &Config,
    request: DatabaseRequest,
    request_id: Option<Uuid>,
    runtime: &tokio::runtime::Runtime,
    cancellation: &PluginCancellation,
    connector: &MssqlConnector
) -> Result<DatabaseResponse, DatabaseError> {
    let _guard = runtime.enter();

    if cancellation.is_cancelled() {
        return Err(DatabaseError::new(DatabaseErrorKind::Query, "database request cancelled"));
    }

    let connector = connector.establish(config).map_err(|error| {
        log::error!(
            target: "MolgenDB",
            "MolgenDB -> failed to establish database connector: {}",
            error
        );
        database_error(DatabaseErrorKind::Connection, error)
    })?;

    let cancellation = *cancellation;
    runtime.block_on(
        PluginContracts::ApiContract::with_request_correlation_id_async(
            request_id,
            async move {
                tokio::select! {
                    result = async {
                        match request {
                            DatabaseRequest::Query(request) => query(&connector, request).await,
                            DatabaseRequest::Execute(request) => execute_statement(&connector, request).await,
                        }
                    } => result,
                    _ = wait_for_cancellation(cancellation) => {
                        Err(DatabaseError::new(DatabaseErrorKind::Query, "database request cancelled"))
                    }
                }
            },
        ),
    )
}
