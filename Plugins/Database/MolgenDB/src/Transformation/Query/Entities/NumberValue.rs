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
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::NumberValueResultData,
};
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

#[cfg(feature = "analysis_db")]
pub(crate) async fn GetIntValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    formValueId: &mut Option<String>,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression =
        GetQueryExpression(&QueryType::QueryNumberValueResultData.to_string()).unwrap();
    let valueVec = fetchDataAsync::<NumberValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !valueVec.is_empty() {
        if let Some(value) = valueVec.first() {
            *formValueId = Some(value.formValueId.clone());
            if let Some(value) = value.value {
                return Ok(serde_json::Value::from(value as i64));
            }
        }
    }

    Ok(serde_json::Value::Null)
}

#[cfg(feature = "analysis_db")]
pub(crate) async fn GetFloatValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    formValueId: &mut Option<String>,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression =
        GetQueryExpression(&QueryType::QueryNumberValueResultData.to_string()).unwrap();
    let valueVec = fetchDataAsync::<NumberValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !valueVec.is_empty() {
        if let Some(value) = valueVec.first() {
            *formValueId = Some(value.formValueId.clone());
            if let Some(value) = value.value {
                return Ok(serde_json::Value::from(value));
            }
        }
    }

    Ok(serde_json::Value::Null)
}

#[cfg(feature = "no_analysis_db")]
pub(crate) async fn GetIntValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression =
        GetQueryExpression(&QueryType::QueryNumberValueResultData.to_string()).unwrap();
    let valueVec = fetchDataAsync::<NumberValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !valueVec.is_empty() {
        if let Some(value) = valueVec.first() {
            if let Some(value) = value.value {
                return Ok(serde_json::Value::from(value as i64));
            }
        }
    }

    Ok(serde_json::Value::Null)
}

#[cfg(feature = "no_analysis_db")]
pub(crate) async fn GetFloatValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression =
        GetQueryExpression(&QueryType::QueryNumberValueResultData.to_string()).unwrap();
    let valueVec = fetchDataAsync::<NumberValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !valueVec.is_empty() {
        if let Some(value) = valueVec.first() {
            if let Some(value) = value.value {
                return Ok(serde_json::Value::from(value));
            }
        }
    }

    Ok(serde_json::Value::Null)
}
