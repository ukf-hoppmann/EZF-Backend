/// This module imports necessary traits and data structures for handling
/// enum value transformations in the MolgenDB plugin. It brings in SQL script
/// utilities for query and write expressions, as well as internal data types
/// for representing enum options and values.
use crate::{
    DataAccess::SqlScripts::{GetQueryExpression, GetWriteExpression},
    InternalData::Scheme::{EnumOptionsResultData, EnumValueResultData},
};
use serde_json::Value;
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::{executeAsync, fetchDataAsync};
use Infrastructure::Datasource::{QueryType, WriteToDBType};

pub(crate) async fn SetEnumValue(
    patientId: &String,
    processValueId: &String,
    formId: &String,
    formValueId: &String,
    fieldId: &String,
    userId: &String,
    value: &Value,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    // let expression = GetQueryExpression(&QueryType::QueryEnumValueResultData.to_string()).unwrap();
    // let enumOptionsResult = fetchDataAsync::<EnumValueResultData>(
    //     &expression,
    //     &[fieldId, patientId, processValueId, formId, formValueId],
    //     transaction,
    // )
    // .await?;

    // let mut affectedRows = 0;
    // let expression = GetWriteExpression(&WriteToDBType::DeactivateEnumValue.to_string()).unwrap();

    // // then set all these found items to non active
    // for enumOption in enumOptionsResult.iter() {
    //     executeAsync(
    //         &expression,
    //         &[formValueId, &enumOption.enum_id],
    //         transaction,
    //     )
    //     .await?;
    // }

    let mut affectedRows = 0;

    InvalidateEnumValue(
        patientId,
        processValueId,
        formId,
        formValueId,
        fieldId,
        transaction,
    )
    .await?;

    // then get the enum id of the enum option
    // that is selected in the form
    let expression =
        GetQueryExpression(&QueryType::QueryEnumOptionsResultData.to_string()).unwrap();
    let enumOptionsResult =
        fetchDataAsync::<EnumOptionsResultData>(&expression, &[fieldId, formId], transaction)
            .await?;

    if let Some(enumOption) = value.as_str() {
        let enumValue = enumOption.to_lowercase();
        let enumOptionResultData = enumOptionsResult
            .iter()
            .enumerate()
            .find(|s| s.1.enum_option.to_lowercase().eq(&enumValue));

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
    }

    Ok(affectedRows)
}

pub(crate) async fn InvalidateEnumValue(
    patientId: &String,
    processValueId: &String,
    formId: &String,
    formValueId: &String,
    fieldId: &String,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;

    let expression = GetQueryExpression(&QueryType::QueryEnumValueResultData.to_string()).unwrap();
    let enumOptionsResult = fetchDataAsync::<EnumValueResultData>(
        &expression,
        &[fieldId, patientId, processValueId, formId, formValueId],
        transaction,
    )
    .await?;

    let expression = GetWriteExpression(&WriteToDBType::DeactivateEnumValue.to_string()).unwrap();
    for enumOption in enumOptionsResult.iter() {
        let transactionResult = executeAsync(
            &expression,
            &[formValueId, &enumOption.enum_id],
            transaction,
        )
        .await?;
        affectedRows += transactionResult.rows_affected();
    }

    Ok(affectedRows)
}
