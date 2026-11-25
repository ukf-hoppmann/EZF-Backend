use super::transaction::{ TransT, Transaction };
use super::Row;
use super::TransactStart;
use super::{ Client, Param };
use crate::errors::Result;
use crate::ExecuteResult;
use async_trait::async_trait;
use std::sync::Arc;
use std::time::Duration;

use tiberius::{ Config, ToSql };
mod pool;
use pool::Pool;

pub(crate) mod transaction;

#[derive(Clone)]
pub struct MssqlClient {
    pool: Arc<Pool>,
}

#[async_trait]
impl TransactStart for MssqlClient {
    async fn begin<'t>(&'t self) -> Result<Transaction<'t>> {
        let conn = self.pool.get().await?;
        log::debug!("TransactStart: building transaction");
        let trans = transaction::MssqlTransaction::new(conn).await?;
        let inner = TransT::Mssql(trans);
        Ok(Transaction::new(inner))
    }
}


/// Configurable idle validation interval for pooled MSSQL connections.
/// A value of 0 preserves validation on every checkout; larger values validate only
/// connections that have been idle in the pool for at least that many seconds.
fn pool_validation_interval() -> Duration {
    const DEFAULT_SECONDS: u64 = 0;
    match std::env::var("EZF_MSSQL_POOL_VALIDATION_INTERVAL_SECS") {
        Ok(value) => match value.trim().parse::<u64>() {
            Ok(seconds) => Duration::from_secs(seconds),
            Err(_) => {
                log::warn!(
                    "Invalid EZF_MSSQL_POOL_VALIDATION_INTERVAL_SECS={:?}; using {} (validate every checkout)",
                    value, DEFAULT_SECONDS
                );
                Duration::from_secs(DEFAULT_SECONDS)
            }
        },
        Err(_) => Duration::from_secs(DEFAULT_SECONDS),
    }
}

pub async fn connect(cs: &str, poolsize: usize) -> Result<MssqlClient> {
    let mgr = bb8_tiberius::ConnectionManager::build(cs)?;
    let pool = Pool::new(mgr, poolsize, pool_validation_interval());
    Ok(MssqlClient { pool })
}

impl MssqlClient {
    /// Creates the welds client directly from tiberus configuration
    /// for more flexible handling e.g. to avoid TLS handshaking.
    pub fn new(cfg: Config, poolsize: usize) -> Result<MssqlClient> {
        let mgr = bb8_tiberius::ConnectionManager::new(cfg);
        let pool = Pool::new(mgr, poolsize, pool_validation_interval());
        Ok(MssqlClient { pool })
    }

    /// Returns a reference to the underlying tiberius connection
    /// useful when you want to access the database yourself without welds
    pub fn as_tiberius_pool(&self) -> Arc<Pool> {
        self.pool.clone()
    }
}

#[async_trait]
impl Client for MssqlClient {
    async fn execute(&self, sql: &str, params: &[&(dyn Param + Sync)]) -> Result<ExecuteResult> {
        let conn = self.pool.get().await?;
        conn.execute(sql, params).await
    }

    async fn fetch_rows(&self, sql: &str, params: &[&(dyn Param + Sync)]) -> Result<Vec<Row>> {
        let conn = self.pool.get().await?;
        conn.fetch_rows(sql, params).await
    }

    async fn fetch_many<'s, 'args, 't>(
        &self,
        args: &[crate::Fetch<'s, 'args, 't>]
    ) -> Result<Vec<Vec<Row>>> {
        let conn = self.pool.get().await?;
        conn.fetch_many(args).await
    }

    fn syntax(&self) -> crate::Syntax {
        crate::Syntax::Mssql
    }
}

pub trait MssqlParam {
    fn add_param<'a>(&'a self, args: Vec<&'a dyn ToSql>) -> Vec<&'a dyn ToSql>;
}

impl<T> MssqlParam for T where T: Clone + 'static + ToSql {
    fn add_param<'a>(&'a self, mut args: Vec<&'a dyn ToSql>) -> Vec<&'a dyn ToSql> {
        args.push(self);
        args
    }
}
