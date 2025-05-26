//! This module provides functionality for updating forms in the database.
//!
//! It imports SQL script utilities for generating query and write expressions,
//! as well as internal data structures and types related to users, field types,
//! and scheme result data for form and process value IDs.
use crate::{
    DataAccess::SqlScripts::{GetQueryExpression, GetWriteExpression},
    InternalData::{
        users::DBUser,
        KindOfFieldType,
        Scheme::{FormValueIdResultData, ProcessValueIdByPatientIdAndProcessIdResultData},
    },
};
use base64::{engine::general_purpose, Engine};
use welds::{Client, WeldsError};
use Common::Database::MsSql::ConnectionFactory::{executeAsync, fetchData, fetchDataAsync};
use Entities::Data::FormData::Form;
use Infrastructure::Datasource::{QueryType, WriteToDBType};

pub(crate) async fn InsertOrUpdateForm(
    expressions: &Vec<String>,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let userExpression = GetQueryExpression(&QueryType::QueryUser.to_string()).unwrap();
    let user = fetchData::<DBUser>(
        &userExpression,
        &[&crate::CURRENT_USERNAME.to_string()],
        transaction,
    )?;

    let userId = user.first().unwrap().id.clone();
    let mut affectedRows = 0;
    let firstOption = expressions[0].split_once(':');
    let first = firstOption.as_ref().unwrap();
    let sqlScripts: Vec<_> = first.1.split(':').collect();

    let mut formvaluesExpression = String::default();
    let mut insertprocessvaluesExpression = String::default();
    let mut updateprocessvaluesExpression = String::default();

    for expression in sqlScripts.iter() {
        let expressionEnum = expression.parse::<WriteToDBType>();
        if let Ok(expr) = expressionEnum {
            match expr {
                WriteToDBType::InsertProcessValues => {
                    insertprocessvaluesExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::UpdateProcessValues => {
                    updateprocessvaluesExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertOrUpdateFormValues => {
                    formvaluesExpression = GetWriteExpression(expression).unwrap();
                }
                _ => unimplemented!(),
            }
        }
    }

    let paramStr = first.0.trim().to_string();
    let params: Vec<_> = paramStr.split(';').collect();
    if 5 == params.len() {
        let isNew = params[0].trim().to_lowercase().parse::<bool>().unwrap();
        let mut processValueId = params[1].trim().to_lowercase().to_string();
        let mut patientId = params[2].trim().to_lowercase().to_string();
        let mut processId = params[3].trim().to_lowercase().to_string();
        let encodedJson = general_purpose::STANDARD.decode(&params[4].to_string());
        if let Ok(decodedJson) = encodedJson {
            let json = String::from_utf8(decodedJson).unwrap();
            let formResult = serde_json::from_str::<Form>(&json);
            if let Ok(form) = formResult {
                if isNew {
                    let transactionResult = executeAsync(
                        &insertprocessvaluesExpression,
                        &[&processValueId, &patientId, &processId, &1, &userId],
                        transaction,
                    )
                    .await?;
                    affectedRows = transactionResult.rows_affected();
                    // let expression = GetQueryExpression(
                    //     &QueryType::QueryProcessValueIdByPatientIdAndProcessIdResultData
                    //         .to_string(),
                    // )
                    // .unwrap();
                    // let processValueIdResult =
                    //     fetchDataAsync::<ProcessValueIdByPatientIdAndProcessIdResultData>(
                    //         &expression,
                    //         &[&patientId, &processId, &userId],
                    //         transaction,
                    //     )
                    //     .await?;
                    // processValueId = processValueIdResult.last().unwrap().id.clone();
                } else {
                    let expression = GetQueryExpression(
                        &QueryType::QueryProcessValueIdByPatientIdAndProcessIdResultData
                            .to_string(),
                    )
                    .unwrap();
                    let processValueIdResults =
                        fetchDataAsync::<ProcessValueIdByPatientIdAndProcessIdResultData>(
                            &expression,
                            &[&patientId, &processId, &userId],
                            transaction,
                        )
                        .await?;
                    let foundProcessValueIdOption = processValueIdResults
                        .iter()
                        .enumerate()
                        .find(|s| s.1.id.eq(&processValueId));
                    if let Some(foundProcessValueId) = foundProcessValueIdOption {
                        processValueId = foundProcessValueId.1.id.clone();
                        patientId = foundProcessValueId.1.patientId.clone();
                        processId = foundProcessValueId.1.processId.clone();

                        let transactionResult = executeAsync(
                            &updateprocessvaluesExpression,
                            &[
                                &processValueId,
                                &patientId,
                                &processId,
                                &(form.form_position + 1),
                                &userId,
                            ],
                            transaction,
                        )
                        .await?;
                        affectedRows = transactionResult.rows_affected();
                    }
                }

                let transactionResult = executeAsync(
                    &formvaluesExpression,
                    &[&processValueId, &form.form_id, &patientId, &userId],
                    transaction,
                )
                .await?;
                affectedRows += transactionResult.rows_affected();

                // get the form value id of the form values mapping table
                let expression =
                    GetQueryExpression(&QueryType::QueryFormValueIdResultData.to_string()).unwrap();
                let formValueIdResult = fetchDataAsync::<FormValueIdResultData>(
                    &expression,
                    &[&patientId, &processValueId, &form.form_id, &userId],
                    transaction,
                )
                .await?;

                let formValueId = formValueIdResult.first().unwrap().id.clone();

                let fields = form.form_fields.unwrap();
                for field in fields.iter() {
                    let fieldEnumTypeResult =
                        field.field_type.to_uppercase().parse::<KindOfFieldType>();
                    if let Ok(fieldEnumType) = fieldEnumTypeResult {
                        match fieldEnumType {
                            KindOfFieldType::ENUM => {
                                if !field.field_value.is_null() {
                                    affectedRows += super::Entities::EnumValue::SetEnumValue(
                                        &patientId,
                                        &processValueId,
                                        &form.form_id,
                                        &formValueId,
                                        &field.field_id,
                                        &userId,
                                        &field.field_value,
                                        transaction,
                                    )
                                    .await?;
                                }
                            }
                            KindOfFieldType::STR => {
                                if !field.field_value.is_null() {
                                    affectedRows += super::Entities::TextValue::SetTextValue(
                                        &formValueId,
                                        &field.field_id,
                                        &userId,
                                        &field.field_value,
                                        transaction,
                                    )
                                    .await?;
                                }
                            }
                            KindOfFieldType::INTEGER => {
                                if !field.field_value.is_null() {
                                    affectedRows += super::Entities::NumberValue::SetIntValue(
                                        &formValueId,
                                        &field.field_id,
                                        &userId,
                                        &field.field_value,
                                        transaction,
                                    )
                                    .await?;
                                }
                            }
                            KindOfFieldType::DATE => {
                                if !field.field_value.is_null() {
                                    affectedRows += super::Entities::DatetimeValue::SetDateValue(
                                        &formValueId,
                                        &field.field_id,
                                        &userId,
                                        &field.field_value,
                                        transaction,
                                    )
                                    .await?;
                                }
                            }
                            KindOfFieldType::DATETIME => {
                                if !field.field_value.is_null() {
                                    affectedRows +=
                                        super::Entities::DatetimeValue::SetDatetimeValue(
                                            &formValueId,
                                            &field.field_id,
                                            &userId,
                                            &field.field_value,
                                            transaction,
                                        )
                                        .await?;
                                }
                            }
                            KindOfFieldType::BOOL => {
                                if !field.field_value.is_null() {
                                    affectedRows += super::Entities::BooleanValue::SetBoolValue(
                                        &formValueId,
                                        &field.field_id,
                                        &userId,
                                        &field.field_value,
                                        transaction,
                                    )
                                    .await?;
                                }
                            }
                            KindOfFieldType::FLOAT => {
                                if !field.field_value.is_null() {
                                    affectedRows += super::Entities::NumberValue::SetFloatValue(
                                        &formValueId,
                                        &field.field_id,
                                        &userId,
                                        &field.field_value,
                                        transaction,
                                    )
                                    .await?;
                                }
                            }
                            _ => unreachable!(),
                        }
                    }
                }
            }
        }
    }

    Ok(affectedRows)
}
