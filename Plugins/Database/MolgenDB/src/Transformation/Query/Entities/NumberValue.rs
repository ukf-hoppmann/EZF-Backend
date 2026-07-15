/// Retrieves an integer value from the database for the specified field, patient, process, and form IDs.
///
/// # Parameters
/// - `fieldId`: The ID of the field to query.
/// - `patientId`: The ID of the patient.
/// - `processValueId`: The ID of the process value.
/// - `formId`: The ID of the form.
/// - `formValueId`: (Only for `analyse_db` feature) Mutable reference to an optional form value ID, which will be set if a value is found.
/// - `connector`: The database client to use for the query.
///
/// # Returns
/// Returns a `serde_json::Value` containing the integer value if found, or `serde_json::Value::Null` if not found.
///
/// # Errors
/// Returns an error if the database query fails.
///
/// # Feature Flags
/// - `analyse_db`: Includes `formValueId` parameter and sets it if a value is found.
/// - `noanalyse_db`: Omits `formValueId` parameter.
///
/// # Example
/// ```ignore
/// let value = GetIntValue(&field_id, &patient_id, &process_value_id, &form_id, &mut form_value_id, connector).await?;
/// ```
use crate::{
    DataAccess::SqlAssets::get_query_expression,
    InternalData::Scheme::NumberValueResultData,
};
use serde_json::Value;
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

pub(crate) async fn GetIntValue(
    fieldId: &str,
    patientId: &str,
    processValueId: &str,
    formId: &str,
    formValueId: &mut Option<String>,
    connector: &dyn Client
) -> anyhow::Result<Value, WeldsError> {
    let expression = get_query_expression(QueryType::QueryNumberValueResultData)?;
    let valueVec = fetchDataAsync::<NumberValueResultData>(
        &expression,
        &[
            &fieldId.to_string(),
            &patientId.to_string(),
            &processValueId.to_string(),
            &formId.to_string(),
        ],
        connector
    ).await?;
    if !valueVec.is_empty() {
        let current_form_value_id = formValueId.as_deref();
        let foundFormValueId = valueVec
            .into_iter()
            .find(|f| current_form_value_id == Some(f.formValueId.as_str()));
        if let Some(value) = foundFormValueId.as_ref() {
            *formValueId = Some(value.formValueId.clone());
            if let Some(value) = value.value {
                return Ok(serde_json::Value::from(value as i64));
            }
        }
    }

    Ok(serde_json::Value::Null)
}

pub(crate) async fn GetFloatValue(
    fieldId: &str,
    patientId: &str,
    processValueId: &str,
    formId: &str,
    formValueId: &mut Option<String>,
    connector: &dyn Client
) -> anyhow::Result<Value, WeldsError> {
    let expression = get_query_expression(QueryType::QueryNumberValueResultData)?;
    let valueVec = fetchDataAsync::<NumberValueResultData>(
        &expression,
        &[
            &fieldId.to_string(),
            &patientId.to_string(),
            &processValueId.to_string(),
            &formId.to_string(),
        ],
        connector
    ).await?;
    if !valueVec.is_empty() {
        let current_form_value_id = formValueId.as_deref();
        let foundFormValueId = valueVec
            .into_iter()
            .find(|f| current_form_value_id == Some(f.formValueId.as_str()));
        if let Some(value) = foundFormValueId.as_ref() {
            *formValueId = Some(value.formValueId.clone());
            if let Some(value) = value.value {
                return Ok(serde_json::Value::from(value));
            }
        }
    }

    Ok(serde_json::Value::Null)
}
