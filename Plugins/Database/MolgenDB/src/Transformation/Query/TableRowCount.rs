/// Asynchronously retrieves the row count for a specified table using a query expression.
///
/// # Arguments
///
/// * `expressions` - A vector of strings containing query options. The first element should contain the query expression and table name separated by a semicolon.
/// * `repository` - A mutable reference to a boxed `ResultDataRepository` where the result will be stored.
/// * `connector` - A reference to a database client implementing the `Client` trait.
///
/// # Returns
///
/// Returns a `Result` containing a vector of `DbState<TableRowCountResultData>` on success, or a `WeldsError` on failure.
///
/// # Errors
///
/// Returns an error if the table name is missing or invalid, or if the query execution fails.
///
/// # Example
///
/// ```rust
/// let expressions = vec!["query_expression;table_name".to_string()];
/// let mut repository = Box::new(ResultDataRepository::new());
/// let result = GetTableRowCount(&expressions, &mut repository, &connector).await;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::TableRowCountResultData,
};
use uuid::Uuid;
use welds::{state::DbState, Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Entities::{
    Data::Result::ResultData, Repositories::ResultDataRepository::ResultDataRepository,
};

pub(crate) async fn GetTableRowCount(
    expressions: &Vec<String>,
    repository: &mut Box<ResultDataRepository>,
    connector: &dyn Client,
) -> anyhow::Result<Vec<DbState<TableRowCountResultData>>, WeldsError> {
    let options = expressions[0].split(';').collect::<Vec<&str>>();
    let ref expression = GetQueryExpression(&options.iter().nth(0).unwrap()).unwrap();
    let table = options.into_iter().nth(1);
    if let Some(tableName) = table {
        let tableRowCount = fetchDataAsync::<TableRowCountResultData>(
            expression,
            &[&tableName.to_string()],
            connector,
        )
        .await?;

        if tableRowCount.is_empty() {
            return Err(WeldsError::Other(anyhow::anyhow!(
                "No rows found for the specified table {:?}",
                tableName
            )));
        }

        let result = tableRowCount.first().as_ref().unwrap().counter.to_string();
        let resultData = Box::new(ResultData {
            id: Uuid::default(),
            result,
        });

        repository.result = Some(resultData);
        return Ok(tableRowCount);
    }

    Err(WeldsError::Other(anyhow::anyhow!(
        "Invalid table name: {:?}",
        table
    )))
}
