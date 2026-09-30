/// Module for MS SQL database operations and connection management.
///
/// The module keeps the MSSQL connection pool lifecycle in `Connector` and the
/// query construction/execution in `Engine`. Connection pooling remains
/// process-local and is reused across connector requests.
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
use crate::Database::MsSql::Engine::ms_sql_query_factory;
#[cfg(feature = "db_mssql")]
use crate::Database::SqlBuilder;
#[cfg(feature = "db_mssql")]
use welds::state::DbState;
#[cfg(feature = "db_mssql")]
use welds::{ Client, Row, TransactStart };
#[cfg(feature = "db_mssql")]
use welds_connections::mssql::MssqlClient;
#[cfg(feature = "db_mssql")]
use welds_connections::row::MssqlRowWrapper;
#[cfg(feature = "db_mssql")]
use welds_connections::ExecuteResult;

#[cfg(feature = "db_mssql")]
pub(crate) fn establish_connector(
    config: &crate::Database::MsSql::Config::MsSqlConfig::Config
) -> anyhow::Result<MssqlClient, welds_connections::Error> {
    Connector::establish_connector(config)
}

#[cfg(feature = "db_mssql")]
pub(crate) fn remove_connector() -> anyhow::Result<(), String> {
    Connector::remove_connector()
}

#[cfg(feature = "db_mssql")]
pub(crate) fn fetch_data<T>(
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
        for param in params {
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

#[cfg(feature = "db_mssql")]
pub(crate) async fn fetch_data_async<T>(
    sql: &str,
    params: &[&(dyn welds_connections::Param + Sync)],
    connector: &dyn Client
)
    -> anyhow::Result<Vec<DbState<T>>, WeldsError>
    where T: TryFrom<Row>, WeldsError: From<<T as TryFrom<Row>>::Error>
{
    let mut builder = SqlBuilder::new(sql);
    for param in params {
        builder.push_param(param.clone_box());
    }

    ms_sql_query_factory::load_data::<T>(&builder, connector).await
}

#[cfg(feature = "db_mssql")]
pub(crate) fn fetch_data_sequentially<T>(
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
        for param in params {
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

#[cfg(feature = "db_mssql")]
pub(crate) async fn fetch_data_sequentially_async<T>(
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
    for param in params {
        builder.push_param(param.clone_box());
    }

    ms_sql_query_factory::load_data_sequentially::<T>(&builder, connector).await
}

#[cfg(feature = "db_mssql")]
pub(crate) fn execute(
    sql: &str,
    params: &[&(dyn welds_connections::Param + Sync)],
    connector: &mut MssqlClient
) -> anyhow::Result<ExecuteResult, WeldsError> {
    let result = async_std::task::block_on(async {
        let transaction = connector.begin().await?;

        let mut builder = SqlBuilder::new(sql);
        for param in params {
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

#[cfg(feature = "db_mssql")]
pub(crate) async fn execute_async(
    sql: &str,
    params: &[&(dyn welds_connections::Param + Sync)],
    connector: &dyn Client
) -> anyhow::Result<ExecuteResult, WeldsError> {
    let mut builder = SqlBuilder::new(sql);
    for param in params {
        builder.push_param(param.clone_box());
    }

    ms_sql_query_factory::execute(&builder, connector).await
}

#[cfg(feature = "db_mssql")]
pub(crate) fn is_connected() -> bool {
    Connector::is_connected()
}
