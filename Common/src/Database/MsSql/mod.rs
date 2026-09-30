/// Module for MS SQL database operations and connection management.
///
/// This module provides:
/// - Configuration management through `MsSqlConfigFactory` singleton pattern
/// - Connection pooling and lifecycle management via `MsSqlConnectionFactory`
/// - Query execution (sync and async) for typed and sequential data retrieval
/// - Transaction support with automatic rollback on errors
///
/// # Features
/// The MS SQL connection factory is only compiled when the `db_mssql` feature is enabled.
///
/// # Traits
/// - `SequentiallyData<T>`: Trait for converting database rows to domain types
///
/// # Usage
/// ```ignore
/// // Establish connection
/// let config = MsSqlConfigFactory::create(path, json_config)?;
/// let client = MsSqlConnectionFactory::establishConnector(&config)?;
///
/// // Execute query
/// let results = MsSqlConnectionFactory::fetchData::<MyType>(sql, &params, &mut client)?;∂∂∂∂∂∂∂∂∂∂
///
/// // Clean up
/// MsSqlConnectionFactory::removeConnector()?;
/// ```
///
/// # Transaction Handling
/// All database operations are wrapped in transactions that automatically:
/// - Commit on successful operations
/// - Rollback on errors
/// - Release connection locks safely
pub mod Config;
pub(crate) mod Connector;
pub(crate) mod Engine;

use welds::WeldsError;

pub trait SequentiallyData<T>: Sized {
    type Error;
    fn try_from(row: &T) -> anyhow::Result<Self, Self::Error>;
    fn from(err: welds_connections::Error) -> WeldsError {
        WeldsError::Database(err)
    }
}

pub(crate) mod MsSqlConfigFactory {
    use crate::Database::MsSql::Config::MsSqlConfig::Config;
    use std::sync::{ Mutex, OnceLock };

    pub(crate) struct SingletonReader {
        inner: Mutex<Config>,
    }

    pub(crate) fn create(path: &str, json: &str) -> Result<Config, String> {
        static INSTANCE: OnceLock<SingletonReader> = OnceLock::new();

        let parsed_config = Config::builder().read_config(json)?.build(Some(path));

        let instance = INSTANCE.get_or_init(|| SingletonReader {
            inner: Mutex::new(parsed_config.clone()),
        });

        instance.inner
            .lock()
            .map(|config| config.to_owned())
            .map_err(|error| error.to_string())
    }
}

#[cfg(feature = "db_mssql")]
pub(crate) mod MsSqlConnectionFactory {
    use crate::Database::MsSql::Config::MsSqlConfig::Config;
    use crate::Database::MsSql::Connector::MsSqlConnection::DbConnection;
    use crate::Database::MsSql::Engine::ms_sql_query_factory::{ self };
    use crate::Database::MsSql::SequentiallyData;
    use crate::Database::SqlBuilder;
    use std::sync::{ Mutex, OnceLock };
    use welds::state::DbState;
    use welds::{ Client, Row, TransactStart, WeldsError };
    use welds_connections::mssql::MssqlClient;
    use welds_connections::ExecuteResult;
    use welds_connections::row::MssqlRowWrapper;

    pub(crate) struct SingletonReader {
        pub inner: Mutex<DbConnection>,
    }

    pub(crate) fn getInstance() -> &'static SingletonReader {
        static INSTANCE: OnceLock<SingletonReader> = OnceLock::new();
        INSTANCE.get_or_init(|| SingletonReader {
            inner: Mutex::new(DbConnection::default()),
        })
    }

    pub(crate) fn establishConnector(
        config: &Config
    ) -> anyhow::Result<MssqlClient, welds_connections::Error> {
        let s = getInstance();
        let mut data = s.inner.lock().map_err(|error|
            welds_connections::Error::JsonParseError("Mutex".to_string(), error.to_string())
        )?;

        if let Some(client) = data.client.as_ref() {
            crate::Logging::Logger::Log::Dump(
                "MSSQL connector reused from existing connection pool",
                crate::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Debug,
                &[]
            );
            return Ok(client.clone());
        }

        crate::Logging::Logger::Log::Dump(
            "MSSQL connector -> creating connection pool",
            crate::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Info,
            &[]
        );

        let client = match async_std::task::block_on(fetchMssqlConnection(config)) {
            Ok(client) => client,
            Err(error) => {
                crate::Logging::Logger::Log::Dump(
                    "MSSQL connector -> connection pool creation/validation failed: {}",
                    crate::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Error,
                    &[&error.to_string()]
                );
                return Err(error);
            }
        };
        data.client = Some(client.clone());
        crate::Logging::Logger::Log::Dump(
            "MSSQL connector -> connection pool ready",
            crate::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Info,
            &[]
        );
        Ok(client)
    }

    pub(crate) fn removeConnector() -> anyhow::Result<(), String> {
        let s = getInstance();
        let mut data = s.inner.lock().map_err(|error| error.to_string())?;
        let had_client = data.client.take().is_some();
        crate::Logging::Logger::Log::Dump(
            "MSSQL connector -> pool released (active: {})",
            crate::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Info,
            &[&had_client.to_string()]
        );
        Ok(())
    }

    pub fn fetchData<T>(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &mut MssqlClient
    )
        -> anyhow::Result<Vec<DbState<T>>, WeldsError>
        where T: TryFrom<Row>, WeldsError: From<<T as TryFrom<Row>>::Error>
    {
        let result = async_std::task::block_on(async {
            let transaction = connector.begin().await?;

            let mut builder = SqlBuilder::new(sql);
            for param in params.into_iter() {
                builder.push_param(param.clone_box());
            }

            let result = ms_sql_query_factory::load_data::<T>(&builder, &transaction).await;
            if result.is_ok() {
                transaction.commit().await?;
            } else {
                transaction.rollback().await?;
            }
            result
        });

        result
    }

    pub(crate) async fn fetchDataAsync<T>(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &dyn Client
    )
        -> anyhow::Result<Vec<DbState<T>>, WeldsError>
        where T: TryFrom<Row>, WeldsError: From<<T as TryFrom<Row>>::Error>
    {

        let mut builder = SqlBuilder::new(sql);
        for param in params.into_iter() {
            builder.push_param(param.clone_box());
        }

        let result = ms_sql_query_factory::load_data::<T>(&builder, connector).await;
        result
    }

    pub(crate) fn fetchDataSequentially<T>(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &mut MssqlClient
    )
        -> anyhow::Result<Vec<T>, WeldsError>
        where
            T: SequentiallyData<MssqlRowWrapper>,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {
        let result = async_std::task::block_on(async {
            let transaction = connector.begin().await?;

            let mut builder = SqlBuilder::new(sql);
            for param in params.into_iter() {
                builder.push_param(param.clone_box());
            }

            let result = ms_sql_query_factory::load_data_sequentially::<T>(
                &builder,
                &transaction
            ).await;
            if result.is_ok() {
                transaction.commit().await?;
            } else {
                transaction.rollback().await?;
            }

            result
        });
        result
    }

    pub(crate) async fn fetchDataSequentiallyAsync<T>(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &dyn Client
    )
        -> anyhow::Result<Vec<T>, WeldsError>
        where
            T: SequentiallyData<MssqlRowWrapper>,
            WeldsError: From<<T as SequentiallyData<MssqlRowWrapper>>::Error>
    {

        let mut builder = SqlBuilder::new(sql);
        for param in params.into_iter() {
            builder.push_param(param.clone_box());
        }

        ms_sql_query_factory::load_data_sequentially::<T>(&builder, connector).await
    }

    pub(crate) fn execute(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &mut MssqlClient
    ) -> anyhow::Result<ExecuteResult, WeldsError> {
        let result = async_std::task::block_on(async {
            let transaction = connector.begin().await?;

            let mut builder = SqlBuilder::new(sql);
            for param in params.into_iter() {
                builder.push_param(param.clone_box());
            }

            let result = ms_sql_query_factory::execute(&builder, &transaction).await;
            if result.is_ok() {
                transaction.commit().await?;
            } else {
                transaction.rollback().await?;
            }
            result
        });

        result
    }

    pub(crate) async fn executeAsync(
        sql: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &dyn Client
    ) -> anyhow::Result<ExecuteResult, WeldsError> {

        let mut builder = SqlBuilder::new(sql);
        for param in params.into_iter() {
            builder.push_param(param.clone_box());
        }

        let result = ms_sql_query_factory::execute(&builder, connector).await;
        result
    }

    pub(crate) fn isConnected() -> bool {
        let s = getInstance();
        s.inner
            .lock()
            .map(|data| data.client.is_some())
            .unwrap_or(false)
    }

    async fn fetchMssqlConnection(
        config: &Config
    ) -> anyhow::Result<MssqlClient, welds_connections::Error> {
        DbConnection::establish_connection(config).await
    }
}
