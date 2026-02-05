/// Retrieves the enum value as an ID for a given set of identifiers asynchronously.
///
/// # Parameters
/// - `fieldId`: Reference to the field identifier.
/// - `patientId`: Reference to the patient identifier.
/// - `processValueId`: Reference to the process value identifier.
/// - `formId`: Reference to the form identifier.
/// - `formValueId`: (Only with `analysis_db` feature) Mutable reference to an optional form value identifier, which will be set if a result is found.
/// - `connector`: Reference to the database client.
///
/// # Returns
/// Returns a `Result` containing the enum value ID as a `serde_json::Value` if found, or `serde_json::Value::Null` if not found. Returns a `WeldsError` on failure.
///
/// # Feature Flags
/// - With `analysis_db` feature: Updates `formValueId` if a result is found.
/// - With `no_analysis_db` feature: Does not update `formValueId`.
///
/// # Errors
/// Returns an error if the query expression cannot be retrieved or if the database query fails.
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::EnumOptionResultData,
};
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::QueryType;

#[cfg(feature = "analysis_db")]
pub(crate) async fn GetEnumValueAsId(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    formValueId: &mut Option<String>,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression = GetQueryExpression(&QueryType::QueryEnumOptionResultData.to_string()).unwrap();
    let enumOptions = fetchDataAsync::<EnumOptionResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !enumOptions.is_empty() {
        if let Some(option) = enumOptions.first() {
            *formValueId = Some(option.formValueId.clone());
            return Ok(serde_json::Value::from(option.id.clone()));
        }
    }

    Ok(serde_json::Value::Null)
}

#[cfg(feature = "no_analysis_db")]
pub(crate) async fn GetEnumValueAsId(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let expression = GetQueryExpression(&QueryType::QueryEnumOptionResultData.to_string()).unwrap();
    let enumOptions = fetchDataAsync::<EnumOptionResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId],
        connector,
    )
    .await?;
    if !enumOptions.is_empty() {
        if let Some(option) = enumOptions.first() {
            return Ok(serde_json::Value::from(option.id.clone()));
        }
    }

    Ok(serde_json::Value::Null)
}

pub(crate) fn GetEnumValueAsNameSync(
    fieldId: &String,
    patientId: &String,
    processValueId: &String,
    formId: &String,
    connector: &dyn Client,
) -> anyhow::Result<Value, WeldsError> {
    let transActionResult = async_std::task::block_on(async {
        let expression =
            GetQueryExpression(&QueryType::QueryEnumOptionResultData.to_string()).unwrap();
        let enumOptions = fetchDataAsync::<EnumOptionResultData>(
            &expression,
            &[fieldId, patientId, processValueId, formId],
            connector,
        )
        .await?;
        if !enumOptions.is_empty() {
            if let Some(option) = enumOptions.first() {
                return Ok(serde_json::Value::from(option.option.clone()));
            }
        }
        Ok(serde_json::Value::Null)
    });

    transActionResult
}
