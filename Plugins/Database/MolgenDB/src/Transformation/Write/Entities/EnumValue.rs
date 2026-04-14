use crate::DataAccess::SqlScripts::GetWriteExpression;
use serde_json::Value;
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::executeAsync;
use Infrastructure::Datasource::WriteToDBType;

// pub(crate) async fn SetEnumValue(
//     patientId: &String,
//     processValueId: &String,
//     formId: &String,
//     formValueId: &String,
//     fieldId: &String,
//     userId: &String,
//     value: &Value,
//     transaction: &dyn Client,
// ) -> anyhow::Result<u64, WeldsError> {
//     InvalidateEnumValue(
//         patientId,
//         processValueId,
//         formId,
//         formValueId,
//         fieldId,
//         transaction,
//     )
//     .await?;

//     // then get the enum id of the enum option
//     // that is selected in the form
//     let mut affectedRows = 0;
//     let expression =
//         GetQueryExpression(&QueryType::QueryEnumOptionsResultData.to_string()).unwrap();
//     let enumOptionsResult =
//         fetchDataAsync::<EnumOptionsResultData>(&expression, &[fieldId, formId], transaction)
//             .await?;

//     if let Some(enumOption) = value.as_str() {
//         let enumValue = enumOption.to_lowercase();
//         let enumOptionResultData = enumOptionsResult
//             .iter()
//             .enumerate()
//             .find(|s| s.1.enum_option.to_lowercase().eq(&enumValue));

//         if let Some(enumOption) = enumOptionResultData.as_ref() {
//             let expression =
//                 GetWriteExpression(&WriteToDBType::InsertOrUpdateEnumValue.to_string()).unwrap();

//             let transactionResult = executeAsync(
//                 &expression,
//                 &[formValueId, &enumOption.1.id, fieldId, userId],
//                 transaction,
//             )
//             .await?;
//             affectedRows += transactionResult.rows_affected();
//         }
//     } else {
//         return Err(WeldsError::Other(anyhow::anyhow!(
//             "Invalid enum value format: {:?}",
//             value
//         )));
//     }

//     Ok(affectedRows)
// }

pub(crate) async fn SetEnumValue(
    formValueId: &String,
    fieldId: &String,
    userId: &String,
    value: &Value,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    if let Some(enumId) = value.as_str() {
        let expression = GetWriteExpression(
            &WriteToDBType::InsertOrUpdateEnumValue.to_string()
        ).unwrap();

        let transactionResult = executeAsync(
            &expression,
            &[formValueId, fieldId, &enumId.to_string(), userId],
            transaction
        ).await?;
        affectedRows += transactionResult.rows_affected();
    }

    Ok(affectedRows)
}

pub(crate) async fn _InvalidateEnumValue(
    formValueId: &String,
    fieldId: &String,
    userId: &String,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    let expression = GetWriteExpression(&WriteToDBType::DeactivateEnumValue.to_string()).unwrap();
    let transactionResult = executeAsync(
        &expression,
        &[formValueId, fieldId, userId],
        transaction
    ).await?;
    affectedRows += transactionResult.rows_affected();

    Ok(affectedRows)
}
