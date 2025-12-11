/// Asynchronously retrieves a text value from the database for the specified field, patient, process value, and form IDs.
///
/// # Arguments
/// * `fieldId` - Reference to the field identifier as a `String`.
/// * `patientId` - Reference to the patient identifier as a `String`.
/// * `processValueId` - Reference to the process value identifier as a `String`.
/// * `formId` - Reference to the form identifier as a `String`.
/// * `connector` - Database client implementing the `Client` trait.
///
/// # Returns
/// Returns a `Result` containing either the retrieved value as a `serde_json::Value` or a `WeldsError`.
/// If no value is found, returns `serde_json::Value::Null`.
///
/// # Errors
/// Returns an error if the query expression cannot be retrieved or if the database fetch fails.
///
/// # Example
/// ```rust
/// let result = GetTextValue(&field_id, &patient_id, &process_value_id, &form_id, &connector).await?;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::TextValueResultData,
};
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

pub(crate) async fn GetTextValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression = GetQueryExpression(&QueryType::QueryTextValueResultData.to_string()).unwrap();
    let valueVec = fetchDataAsync::<TextValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !valueVec.is_empty() {
        if let Some(value) = valueVec.first() {
            return Ok(serde_json::Value::from(value.value.clone()));
        }
    }

    Ok(serde_json::Value::Null)
}
