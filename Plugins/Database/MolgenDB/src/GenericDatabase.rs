//! Domain-neutral database execution for the MolgenDB plugin.

use Common::Database::MsSqlWorker::establishConnector;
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
use Common::Database::MsSql::Config::MsSqlConfig::Config;
use uuid::Uuid;
use welds::{ Client, TransactStart };
use welds::connections::Param;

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

    let bound: Vec<Box<dyn Param + Sync>> = request.parameters.iter().map(bind_parameter).collect();
    let parameters: Vec<&(dyn Param + Sync)> = bound.iter().map(Box::as_ref).collect();
    let transaction = connector
        .begin().await
        .map_err(|error| database_error(DatabaseErrorKind::Connection, error))?;
    let rows = transaction
        .fetch_rows(&request.statement, &parameters).await
        .map_err(|error| database_error(DatabaseErrorKind::Query, error));

    match rows {
        Ok(rows) => {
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
            let decoded_rows = match decoded {
                Ok(rows) => rows,
                Err(error) => {
                    let _ = transaction.rollback().await;
                    return Err(error);
                }
            };
            if let Err(error) = transaction.commit().await {
                return Err(database_error(DatabaseErrorKind::Query, error));
            }
            Ok(DatabaseResponse::Query(ResultSet { rows: decoded_rows }))
        }
        Err(error) => {
            let _ = transaction.rollback().await;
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

    let bound: Vec<Box<dyn Param + Sync>> = request.parameters.iter().map(bind_parameter).collect();
    let parameters: Vec<&(dyn Param + Sync)> = bound.iter().map(Box::as_ref).collect();
    let transaction = connector
        .begin().await
        .map_err(|error| database_error(DatabaseErrorKind::Connection, error))?;
    let result = transaction
        .execute(&request.statement, &parameters).await
        .map_err(|error| database_error(DatabaseErrorKind::Query, error));

    match result {
        Ok(result) => {
            transaction
                .commit().await
                .map_err(|error| database_error(DatabaseErrorKind::Query, error))?;
            Ok(
                DatabaseResponse::Execute(ExecutionResult {
                    rows_affected: result.rows_affected(),
                })
            )
        }
        Err(error) => {
            let _ = transaction.rollback().await;
            Err(error)
        }
    }
}

pub(crate) fn execute(
    config: &Config,
    request: DatabaseRequest,
    runtime: &'static tokio::runtime::Runtime
) -> Result<DatabaseResponse, DatabaseError> {
    let _guard = runtime.enter();

    let connector = establishConnector(config).map_err(|error|
        database_error(DatabaseErrorKind::Connection, error)
    )?;

    runtime.block_on(async {
        match request {
            DatabaseRequest::Query(request) => query(&connector, request).await,
            DatabaseRequest::Execute(request) => execute_statement(&connector, request).await,
        }
    })
}
