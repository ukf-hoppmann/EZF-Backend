/// Retrieves the date part of a datetime value from the database for a given set of identifiers.
///
/// # Parameters
/// - `fieldId`: The ID of the field to query.
/// - `patientId`: The ID of the patient.
/// - `processValueId`: The ID of the process value.
/// - `formId`: The ID of the form.
/// - `formValueId`: (analyse_db only) Mutable reference to an optional form value ID, which will be set if a value is found.
/// - `connector`: Database client implementing the `Client` trait.
///
/// # Returns
/// - `Ok(Value)`: The date as a JSON value if found, otherwise `Value::Null`.
/// - `Err(WeldsError)`: If an error occurs during the database operation.
///
/// # Features
/// - When the `analyse_db` feature is enabled, `formValueId` is updated with the found value's form value ID.
/// - When the `noanalyse_db` feature is enabled, `formValueId` is not used.
///
/// # Async
/// This function is asynchronous and should be awaited.
///
/// # Example
/// ```ignore
/// let mut form_value_id = None;
/// let result = GetDateValue(&field_id, &patient_id, &process_value_id, &form_id, &mut form_value_id, connector).await?;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::DatetimeValueResultData,
};
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

#[cfg(feature = "analysis_db")]
pub(crate) async fn GetDateValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    formValueId: &mut Option<String>,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression =
        GetQueryExpression(&QueryType::QueryDatetimeValueResultData.to_string()).unwrap();
    let valueVec = fetchDataAsync::<DatetimeValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !valueVec.is_empty() {
        if let Some(value) = valueVec.first() {
            *formValueId = Some(value.formValueId.clone());
            if let Some(timestamp) = value.timestamp {
                return Ok(serde_json::Value::from(timestamp.date().to_string()));
            }
        }
    }

    Ok(serde_json::Value::Null)
}

#[cfg(feature = "analysis_db")]
pub(crate) async fn GetDatetimeValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    formValueId: &mut Option<String>,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression =
        GetQueryExpression(&QueryType::QueryDatetimeValueResultData.to_string()).unwrap();
    let valueVec = fetchDataAsync::<DatetimeValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !valueVec.is_empty() {
        if let Some(value) = valueVec.first() {
            *formValueId = Some(value.formValueId.clone());
            if let Some(timestamp) = value.timestamp {
                return Ok(serde_json::Value::from(timestamp.to_string()));
            }
        }
    }

    Ok(serde_json::Value::Null)
}

#[cfg(feature = "no_analysis_db")]
pub(crate) async fn GetDateValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression =
        GetQueryExpression(&QueryType::QueryDatetimeValueResultData.to_string()).unwrap();
    let valueVec = fetchDataAsync::<DatetimeValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !valueVec.is_empty() {
        if let Some(value) = valueVec.first() {
            if let Some(timestamp) = value.timestamp {
                return Ok(serde_json::Value::from(timestamp.date().to_string()));
            }
        }
    }

    Ok(serde_json::Value::Null)
}

#[cfg(feature = "no_analysis_db")]
pub(crate) async fn GetDatetimeValue(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression =
        GetQueryExpression(&QueryType::QueryDatetimeValueResultData.to_string()).unwrap();
    let valueVec = fetchDataAsync::<DatetimeValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !valueVec.is_empty() {
        if let Some(value) = valueVec.first() {
            if let Some(timestamp) = value.timestamp {
                return Ok(serde_json::Value::from(timestamp.to_string()));
            }
        }
    }

    Ok(serde_json::Value::Null)
}
