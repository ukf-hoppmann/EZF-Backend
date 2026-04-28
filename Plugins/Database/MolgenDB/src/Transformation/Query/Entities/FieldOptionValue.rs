/// Asynchronously retrieves the ID of a field option for a given field ID.
///
/// This function executes a query to fetch field option result data associated with the provided `fieldId`.
/// If a matching field option is found, its ID is returned as a JSON value. Otherwise, `serde_json::Value::Null` is returned.
///
/// # Arguments
/// * `fieldId` - A reference to the field ID for which the option ID should be retrieved.
/// * `connector` - A reference to the database client used for executing the query.
///
/// # Returns
/// * `Ok(Value)` - The ID of the found field option as a JSON value, or `Null` if not found.
/// * `Err(WeldsError)` - If an error occurs during the query execution.
///
/// # Errors
/// Returns a `WeldsError` if the database query fails.
///
/// # Example
/// ```rust
/// let result = GetFieldOptionAsId(&field_id, &connector).await?;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    InternalData::Scheme::FieldOptionResultData,
};
use serde_json::Value;
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

pub(crate) async fn GetFieldOptionAsId(
    fieldId: &str,
    connector: &dyn Client
) -> anyhow::Result<Value, WeldsError> {
    let expression = GetQueryExpression(
        &QueryType::QueryFieldOptionResultData.to_string()
    ).unwrap();
    let formFieldOptions = fetchDataAsync::<FieldOptionResultData>(
        &expression,
        &[&fieldId.to_string()],
        connector
    ).await?;

    if !formFieldOptions.is_empty() {
        let foundFormFieldOptionId = formFieldOptions.into_iter().find(|f| f.fieldId.eq(fieldId));
        if let Some(formFieldOption) = foundFormFieldOptionId.as_ref() {
            return Ok(serde_json::Value::from(formFieldOption.id.clone()));
        }
    }

    Ok(serde_json::Value::Null)
}
