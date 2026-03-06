/// Retrieves the ID of a child form value as a JSON value.
///
/// Executes a query to fetch child form value result data based on the provided field, patient,
/// process value, and form IDs. If a matching child form is found, returns its ID as a JSON value.
/// Otherwise, returns `serde_json::Value::Null`.
///
/// # Arguments
///
/// * `fieldId` - The ID of the field to query.
/// * `patientId` - The ID of the patient to query.
/// * `processValueId` - The ID of the process value to query.
/// * `formId` - The ID of the form to query.
/// * `connector` - The database client connector.
///
/// # Returns
///
/// * `Ok(Value)` - The ID of the child form as a JSON value, or `Null` if not found.
/// * `Err(WeldsError)` - If an error occurs during the query.
///
/// # Errors
///
/// Returns an error if the query expression cannot be retrieved or if the database query fails.
///
/// # Example
///
/// ```rust
/// let result = GetChildFormAsId(&field_id, &patient_id, &process_value_id, &form_id, connector).await?;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::ChildFormValueResultData,
};
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

#[cfg(feature = "analysis_db")]
pub(crate) async fn GetChildFormAsId(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formValueId: &mut Option<String>,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression =
        GetQueryExpression(&QueryType::QueryChildFormValueResultData.to_string()).unwrap();
    let childForms = fetchDataAsync::<ChildFormValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId],
        connector,
    )
    .await?;
    if !childForms.is_empty() {
        if let Some(childForm) = childForms.first() {
            *formValueId = Some(childForm.formValueId.clone());
            return Ok(serde_json::Value::from(childForm.id.clone()));
        }
    }

    Ok(serde_json::Value::Null)
}

#[cfg(feature = "no_analysis_db")]
pub(crate) async fn GetChildFormAsId(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression =
        GetQueryExpression(&QueryType::QueryChildFormValueResultData.to_string()).unwrap();
    let childForms = fetchDataAsync::<ChildFormValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId],
        connector,
    )
    .await?;
    if !childForms.is_empty() {
        if let Some(childForm) = childForms.first() {
            return Ok(serde_json::Value::from(childForm.id.clone()));
        }
    }

    Ok(serde_json::Value::Null)
}
