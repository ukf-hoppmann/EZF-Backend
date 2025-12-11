/// Asynchronously retrieves the enum value for a given field, patient, process value, and form.
///
/// # Arguments
///
/// * `fieldId` - A reference to the field identifier as a `String`.
/// * `patientId` - A reference to the patient identifier as a `String`.
/// * `processValueId` - A reference to the process value identifier as a `String`.
/// * `formId` - A reference to the form identifier as a `String`.
/// * `connector` - A reference to a database client implementing the `Client` trait.
///
/// # Returns
///
/// Returns a `Result` containing either the enum value as a `serde_json::Value` if found,
/// or `serde_json::Value::Null` if not found. Errors are wrapped in `WeldsError`.
///
/// # Errors
///
/// Returns an error if the query expression cannot be retrieved or if the database query fails.
///
/// # Example
///
/// ```rust
/// let result = GetEnumValue(&field_id, &patient_id, &process_value_id, &form_id, &connector).await?;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::EnumOptionResultData,
};
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

pub(crate) async fn GetEnumValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression = GetQueryExpression(&QueryType::QueryEnumOptionResultData.to_string()).unwrap();
    let valueVec = fetchDataAsync::<EnumOptionResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !valueVec.is_empty() {
        if let Some(enumOption) = valueVec.first() {
            return Ok(serde_json::Value::from(enumOption.option.clone()));
        }
    }

    Ok(serde_json::Value::Null)
}
