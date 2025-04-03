use crate::{
    DataAccess::SqlScripts::{GetQueryExpression, GetWriteExpression},
    InternalData::{users::DBUser, KindOfFieldType, Scheme::FormValueIdResultData},
};
use base64::{engine::general_purpose, Engine};
use welds::{Client, WeldsError};
use Common::Database::MsSql::ConnectionFactory::{executeAsync, fetchData, fetchDataAsync};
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
                let transactionResult = executeAsync(
                    &formvaluesExpression,
                    &[&processId, &form.form_id, &patientId, &userId],
                    transaction,
                )
                .await?;

                affectedRows = transactionResult.rows_affected();

                // get the form value id of the form values mapping table
                let expression =
                    GetQueryExpression(&QueryType::QueryFormValueIdResultData.to_string()).unwrap();
                let formValueIdResult = fetchDataAsync::<FormValueIdResultData>(
                    &expression,
                    &[&patientId, &processId, &form.form_id, &userId],
                    transaction,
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
                                    affectedRows += super::Entities::EnumValue::SetEnumValue(
                                        &patientId,
                                        &processId,
                                        &form.form_id,
                                        &form_value_id,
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
                                        &form_value_id,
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
                                        &form_value_id,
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
                                        &form_value_id,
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
                                            &form_value_id,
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
                                        &form_value_id,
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
                                        &form_value_id,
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
