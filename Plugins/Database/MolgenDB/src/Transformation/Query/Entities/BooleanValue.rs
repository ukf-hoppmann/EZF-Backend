/// Asynchronously retrieves a boolean value from the database for the specified field, patient, process value, and form IDs.
///
/// # Arguments
/// * `fieldId` - The ID of the field to query.
/// * `patientId` - The ID of the patient to query.
/// * `processValueId` - The ID of the process value to query.
/// * `formId` - The ID of the form to query.
/// * `connector` - A reference to the database client.
///
/// # Returns
/// Returns a `serde_json::Value` containing the boolean value if found, or `serde_json::Value::Null` if not found.
///
/// # Errors
/// Returns an error if the query expression cannot be retrieved or if the database query fails.
///
/// # Example
/// ```rust
/// let result = GetBoolValue(&field_id, &patient_id, &process_value_id, &form_id, connector).await?;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::BooleanValueResultData,
};
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

pub(crate) async fn GetBoolValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression =
        GetQueryExpression(&QueryType::QueryBooleanValueResultData.to_string()).unwrap();
    let valueVec = fetchDataAsync::<BooleanValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !valueVec.is_empty() {
        if let Some(value) = valueVec.first() {
            if let Some(val) = value.value {
                return Ok(serde_json::Value::from(val));
            }
        }
    }

    Ok(serde_json::Value::Null)
}
