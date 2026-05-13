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
    InternalData::Scheme::FormFieldOptionsResultData,
};
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

pub(crate) async fn GetFormFieldOptionAsFieldOptionId(
    fieldId: &str,
    connector: &dyn Client
) -> anyhow::Result<Option<Vec<String>>, WeldsError> {
    let expression = GetQueryExpression(
        &QueryType::QueryFormFieldOptionsResultData.to_string()
    ).unwrap();
    let formFieldOptions = fetchDataAsync::<FormFieldOptionsResultData>(
        &expression,
        &[&fieldId.to_string()],
        connector
    ).await?;

    if !formFieldOptions.is_empty() {
        let foundFormFieldOptions = formFieldOptions
            .into_iter()
            .filter(|f| f.fieldId.eq(fieldId))
            .map(|f| f.id.clone())
            .collect::<Vec<String>>();
        if !foundFormFieldOptions.is_empty() {
            return Ok(Some(foundFormFieldOptions));
        }
    }

    Ok(None)
}
