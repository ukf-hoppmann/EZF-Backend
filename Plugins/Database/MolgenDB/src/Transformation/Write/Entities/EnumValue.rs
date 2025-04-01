use welds::{Client, WeldsError};
use Common::Database::MsSql::ConnectionFactory::{executeAsync, fetchData, fetchDataAsync};
use Infrastructure::Datasource::{QueryType, WriteToDBType};

use crate::{
    DataAccess::SqlScripts::{GetQueryExpression, GetWriteExpression},
    InternalData::Scheme::{EnumOptionsResultData, EnumValueResultData},
};

pub(crate) async fn SetEnumValue(
    fieldId: &String,
    patientId: &String,
    processId: &String,
    formId: &String,
    formValueId: &String,
    userId: &String,
    enumValue: &String,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let expression = GetQueryExpression(&QueryType::QueryEnumValueResultData.to_string()).unwrap();
    let enumOptionsResult = fetchDataAsync::<EnumValueResultData>(
        &expression,
        &[fieldId, patientId, processId, formId, formValueId, userId],
        transaction,
    )
    .await?;

    let mut affectedRows = 0;
    let expression = GetWriteExpression(&WriteToDBType::DeactivateEnumValue.to_string()).unwrap();

    // then set all these found items to non active
    for enumOption in enumOptionsResult.iter() {
        executeAsync(
            &expression,
            &[formValueId, &enumOption.enum_id, userId],
            transaction,
        )
        .await?;
    }

    // then get the enum id of the enum option
    // that is selected in the form
    let expression =
        GetQueryExpression(&QueryType::QueryEnumOptionsResultData.to_string()).unwrap();
    let enumOptionsResult =
        fetchData::<EnumOptionsResultData>(&expression, &[fieldId, formId, userId], transaction)?;
    let enumOptionResultData = enumOptionsResult
        .iter()
        .enumerate()
        .find(|s| s.1.enum_option.to_lowercase().eq(enumValue));

    if let Some(enumOption) = enumOptionResultData.as_ref() {
        let expression =
            GetWriteExpression(&WriteToDBType::InsertOrUpdateEnumValue.to_string()).unwrap();

        let transactionResult = executeAsync(
            &expression,
            &[formValueId, &enumOption.1.id, userId],
            transaction,
        )
        .await?;
        affectedRows += transactionResult.rows_affected();
    }

    Ok(affectedRows)
}
