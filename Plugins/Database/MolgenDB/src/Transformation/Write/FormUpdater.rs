use crate::{
    DataAccess::SqlScripts::{GetQueryExpression, GetWriteExpression},
    InternalData::{users::DBUser, KindOfFieldType, Scheme::FormValueIdResultData},
};
use base64::{engine::general_purpose, Engine};
use uuid::Uuid;
use welds::{
    connections::{mssql::MssqlClient, ExecuteResult},
    TransactStart, WeldsError,
};
use Common::Database::MsSql::ConnectionFactory::{executeAsync, fetchData, fetchDataAsync};
use Entities::{
    Data::Result::ResultData, Repositories::ResultDataRepository::ResultDataRepository,
};
use Infrastructure::Datasource::{QueryType, WriteToDBType};

pub(crate) fn InsertOrUpdateForm(
    expressions: &Vec<String>,
    repository: &mut Box<ResultDataRepository>,
    connector: &mut MssqlClient,
) -> anyhow::Result<ExecuteResult, WeldsError> {
    let userExpression = GetQueryExpression(&QueryType::QueryUser.to_string()).unwrap();
    let user = fetchData::<DBUser>(
        &userExpression,
        &[&crate::CURRENT_USERNAME.to_string()],
        connector,
    )?;

    let userId = user.first().unwrap().id.clone();
    let mut result = ExecuteResult::new(0);
    let firstOption = expressions[0].split_once(':');
    let first = firstOption.as_ref().unwrap();
    let sqlScripts: Vec<_> = first.1.split(':').collect();

    let mut formvaluesExpression = String::default();

    for expression in sqlScripts.iter() {
        let expressionEnum = expression.parse::<WriteToDBType>();
        if let Ok(expr) = expressionEnum {
            match expr {
                WriteToDBType::InsertOrUpdateFormValues => {
                    formvaluesExpression = GetWriteExpression(expression).unwrap();
                }
                _ => unimplemented!(),
            }
        }
    }

    let paramStr = first.0.trim().to_string();
    let params: Vec<_> = paramStr.split(';').collect();
    if 3 == params.len() {
        let patientId = params[0].trim().to_lowercase().to_string();
        let processId = params[1].trim().to_lowercase().to_string();
        let encodedJson = general_purpose::STANDARD.decode(&params[2].to_string());
        if let Ok(decodedJson) = encodedJson {
            let json = String::from_utf8(decodedJson).unwrap();

            let formResult = serde_json::from_str::<Entities::Data::PatientProcess::Form>(&json);
            if let Ok(form) = formResult {
                result = async_std::task::block_on(async {
                    let transaction = connector.begin().await?;
                    let mut transactionResult = executeAsync(
                        &formvaluesExpression,
                        &[&processId, &form.form_id, &patientId, &userId],
                        &transaction,
                    )
                    .await;

                    let mut affectedRows = transactionResult.as_ref().unwrap().rows_affected();

                    // get the form value id of the form values mapping table
                    let expression =
                        GetQueryExpression(&QueryType::QueryFormValueIdResultData.to_string())
                            .unwrap();
                    let formValueIdResult = fetchDataAsync::<FormValueIdResultData>(
                        &expression,
                        &[&patientId, &processId, &form.form_id, &userId],
                        &transaction,
                    )
                    .await?;

                    let form_value_id = formValueIdResult.first().unwrap().id.clone();

                    let fields = form.form_fields.unwrap();
                    for field in fields.iter() {
                        let fieldEnumTypeResult =
                            field.field_type.to_uppercase().parse::<KindOfFieldType>();
                        if let Ok(fieldEnumType) = fieldEnumTypeResult {
                            match fieldEnumType {
                                KindOfFieldType::ENUM => {
                                    if !field.field_value.is_null() {
                                        let enum_option =
                                            field.field_value.as_str().unwrap().to_lowercase();

                                        affectedRows += super::Entities::EnumValue::SetEnumValue(
                                            &field.field_id,
                                            &patientId,
                                            &processId,
                                            &form.form_id,
                                            &form_value_id,
                                            &userId,
                                            &enum_option,
                                            &transaction,
                                        )
                                        .await?;

                                        // first get all enum ids belongs to the form and field
                                        // let expression = GetQueryExpression(
                                        //     &QueryType::QueryEnumValueResultData.to_string(),
                                        // )
                                        // .unwrap();
                                        // let enumOptionsResult = fetchData::<EnumValueResultData>(
                                        //     &expression,
                                        //     &[
                                        //         &field.field_id,
                                        //         &patientId,
                                        //         &processId,
                                        //         &form.form_id,
                                        //         &form_value_id,
                                        //         &userId,
                                        //     ],
                                        //     &transaction,
                                        // )?;

                                        // let expression = GetWriteExpression(
                                        //     &WriteToDBType::DeactivateEnumValue.to_string(),
                                        // )
                                        // .unwrap();

                                        // // then set all these found items to non active
                                        // for enumOption in enumOptionsResult.iter() {
                                        //     transactionResult = executeAsync(
                                        //         &expression,
                                        //         &[&form_value_id, &enumOption.enum_id, &userId],
                                        //         &transaction,
                                        //     )
                                        //     .await;
                                        //     affectedRows +=
                                        //         transactionResult.as_ref().unwrap().rows_affected();
                                        // }

                                        // // then get the enum id of the enum option
                                        // // that is selected in the form
                                        // let expression = GetQueryExpression(
                                        //     &QueryType::QueryEnumOptionsResultData.to_string(),
                                        // )
                                        // .unwrap();
                                        // let enumOptionsResult = fetchData::<EnumOptionsResultData>(
                                        //     &expression,
                                        //     &[&field.field_id, &form.form_id, &userId],
                                        //     &transaction,
                                        // )?;
                                        // let enumOptionResultData =
                                        //     enumOptionsResult.iter().enumerate().find(|s| {
                                        //         s.1.enum_option.to_lowercase().eq(&enum_option)
                                        //     });

                                        // if let Some(enumOption) = enumOptionResultData.as_ref() {
                                        //     let expression = GetWriteExpression(
                                        //         &WriteToDBType::InsertOrUpdateEnumValue.to_string(),
                                        //     )
                                        //     .unwrap();

                                        //     transactionResult = executeAsync(
                                        //         &expression,
                                        //         &[&form_value_id, &enumOption.1.id, &userId],
                                        //         &transaction,
                                        //     )
                                        //     .await;
                                        //     affectedRows +=
                                        //         transactionResult.as_ref().unwrap().rows_affected();
                                        // }
                                    }
                                }
                                KindOfFieldType::STR => {
                                    if !field.field_value.is_null() {
                                        let value = field.field_value.as_str();
                                        let expression = GetWriteExpression(
                                            &WriteToDBType::InsertOrUpdateTextValue.to_string(),
                                        )
                                        .unwrap();
                                        transactionResult = executeAsync(
                                            &expression,
                                            &[
                                                &form_value_id,
                                                &field.field_id,
                                                &value.unwrap().to_string(),
                                                &userId,
                                            ],
                                            &transaction,
                                        )
                                        .await;
                                        affectedRows +=
                                            transactionResult.as_ref().unwrap().rows_affected();
                                    }
                                }
                                KindOfFieldType::INTEGER => {
                                    if !field.field_value.is_null() {
                                        let value = field.field_value.as_i64();

                                        let expression = GetWriteExpression(
                                            &WriteToDBType::InsertOrUpdateNumberValue.to_string(),
                                        )
                                        .unwrap();
                                        transactionResult = executeAsync(
                                            &expression,
                                            &[
                                                &form_value_id,
                                                &field.field_id,
                                                &value.unwrap(),
                                                &userId,
                                            ],
                                            &transaction,
                                        )
                                        .await;
                                        affectedRows +=
                                            transactionResult.as_ref().unwrap().rows_affected();
                                    }
                                }
                                KindOfFieldType::DATE => {
                                    if !field.field_value.is_null() {
                                        let value = chrono::NaiveDate::parse_from_str(
                                            field.field_value.as_str().unwrap(),
                                            "%Y-%m-%d",
                                        );
                                        let expression = GetWriteExpression(
                                            &WriteToDBType::InsertOrUpdateDatetimeValue.to_string(),
                                        )
                                        .unwrap();
                                        transactionResult = executeAsync(
                                            &expression,
                                            &[
                                                &form_value_id,
                                                &field.field_id,
                                                &value.unwrap(),
                                                &userId,
                                            ],
                                            &transaction,
                                        )
                                        .await;
                                        affectedRows +=
                                            transactionResult.as_ref().unwrap().rows_affected();
                                    }
                                }
                                KindOfFieldType::DATETIME => {
                                    if !field.field_value.is_null() {
                                        let value = chrono::NaiveDateTime::parse_from_str(
                                            field.field_value.as_str().unwrap(),
                                            "%Y-%m-%d %H:%M:%S",
                                        );

                                        let expression = GetWriteExpression(
                                            &WriteToDBType::InsertOrUpdateDatetimeValue.to_string(),
                                        )
                                        .unwrap();
                                        transactionResult = executeAsync(
                                            &expression,
                                            &[
                                                &form_value_id,
                                                &field.field_id,
                                                &value.unwrap(),
                                                &userId,
                                            ],
                                            &transaction,
                                        )
                                        .await;
                                        affectedRows +=
                                            transactionResult.as_ref().unwrap().rows_affected();
                                    }
                                }
                                KindOfFieldType::BOOL => {
                                    if !field.field_value.is_null() {
                                        let value = field.field_value.as_bool();

                                        let expression = GetWriteExpression(
                                            &WriteToDBType::InsertOrUpdateBooleanValue.to_string(),
                                        )
                                        .unwrap();
                                        transactionResult = executeAsync(
                                            &expression,
                                            &[
                                                &form_value_id,
                                                &field.field_id,
                                                &value.unwrap(),
                                                &userId,
                                            ],
                                            &transaction,
                                        )
                                        .await;
                                        affectedRows +=
                                            transactionResult.as_ref().unwrap().rows_affected();
                                    }
                                }
                                KindOfFieldType::FLOAT => {
                                    if !field.field_value.is_null() {
                                        let value = field.field_value.as_f64();

                                        let expression = GetWriteExpression(
                                            &WriteToDBType::InsertOrUpdateNumberValue.to_string(),
                                        )
                                        .unwrap();
                                        transactionResult = executeAsync(
                                            &expression,
                                            &[
                                                &form_value_id,
                                                &field.field_id,
                                                &value.unwrap(),
                                                &userId,
                                            ],
                                            &transaction,
                                        )
                                        .await;
                                        affectedRows +=
                                            transactionResult.as_ref().unwrap().rows_affected();
                                    }
                                }

                                _ => unreachable!(),
                            }
                        }
                    }

                    if transactionResult.is_ok() {
                        transaction.commit().await?;
                    } else {
                        transaction.rollback().await?;
                    }

                    let result: Result<ExecuteResult, WeldsError> =
                        Ok(ExecuteResult::new(affectedRows));
                    result
                })?;

                let res = Box::new(ResultData {
                    id: Uuid::default(),
                    result: format!("{} rows affected.", result.rows_affected()),
                });

                repository.result = Some(res);
            } else {
                let res = Box::new(ResultData {
                    id: Uuid::default(),
                    result: formResult.err().unwrap().to_string(),
                });

                repository.result = Some(res);
            }
        } else {
            let res = Box::new(ResultData {
                id: Uuid::default(),
                result: encodedJson.err().unwrap().to_string(),
            });

            repository.result = Some(res);
        }
    }

    Ok(result)
}
