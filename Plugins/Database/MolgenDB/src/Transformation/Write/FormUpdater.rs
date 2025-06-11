/// Processes a form by either inserting new process values or updating existing ones,
/// and then inserts or updates the form values and their associated field values in the database.
///
/// # Arguments
///
/// * `isNew` - Indicates whether the form is new (`true`) or should update existing data (`false`).
/// * `form` - Reference to the `Form` struct containing form data and fields.
/// * `userId` - Reference to the user ID performing the operation.
/// * `processValueId` - Mutable reference to the process value ID, updated if necessary.
/// * `patientId` - Mutable reference to the patient ID, updated if necessary.
/// * `processId` - Mutable reference to the process ID, updated if necessary.
/// * `formvaluesExpression` - SQL expression for inserting or updating form values.
/// * `insertprocessvaluesExpression` - SQL expression for inserting process values.
/// * `updateprocessvaluesExpression` - SQL expression for updating process values.
/// * `affectedRows` - Mutable reference to the number of affected rows, updated during execution.
/// * `transaction` - Reference to the database transaction client.
///
/// # Returns
///
/// Returns the total number of affected rows as a `Result<u64, WeldsError>`.
///
/// # Errors
///
/// Returns an error if any database operation fails or if required data is missing.
///
/// # Side Effects
///
/// Updates the provided mutable references (`processValueId`, `patientId`, `processId`, `affectedRows`)
/// with new values as the form is processed.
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

pub(crate) async fn SaveForm(
    form: &Form,
    userId: &String,
    processValueId: &mut String,
    patientId: &mut String,
    formvaluesExpression: &str,
    affectedRows: &mut u64,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let transactionResult = executeAsync(
        &formvaluesExpression,
        &[processValueId, &form.form_id, patientId, userId],
        transaction,
    )
    .await?;
    *affectedRows += transactionResult.rows_affected();

    // get the form value id of the form values mapping table
    let expression =
        GetQueryExpression(&QueryType::QueryFormValueIdResultData.to_string()).unwrap();
    let formValueIdResult = fetchDataAsync::<FormValueIdResultData>(
        &expression,
        &[patientId, processValueId, &form.form_id],
        transaction,
    )
    .await?;

    let formValueId = formValueIdResult.first().unwrap().id.clone();

    let fields = form.form_fields.as_ref().unwrap();
    for field in fields.iter() {
        let fieldEnumTypeResult = field.field_type.to_uppercase().parse::<KindOfFieldType>();
        if let Ok(fieldEnumType) = fieldEnumTypeResult {
            match fieldEnumType {
                KindOfFieldType::ENUM => {
                    if !field.field_value.is_null() {
                        *affectedRows += super::Entities::EnumValue::SetEnumValue(
                            patientId,
                            processValueId,
                            &form.form_id,
                            &formValueId,
                            &field.field_id,
                            userId,
                            &field.field_value,
                            transaction,
                        )
                        .await?;
                    }
                }
                KindOfFieldType::STR => {
                    if !field.field_value.is_null() {
                        *affectedRows += super::Entities::TextValue::SetTextValue(
                            &formValueId,
                            &field.field_id,
                            userId,
                            &field.field_value,
                            transaction,
                        )
                        .await?;
                    }
                }
                KindOfFieldType::INTEGER => {
                    if !field.field_value.is_null() {
                        *affectedRows += super::Entities::NumberValue::SetIntValue(
                            &formValueId,
                            &field.field_id,
                            userId,
                            &field.field_value,
                            transaction,
                        )
                        .await?;
                    }
                }
                KindOfFieldType::DATE => {
                    if !field.field_value.is_null() {
                        *affectedRows += super::Entities::DatetimeValue::SetDateValue(
                            &formValueId,
                            &field.field_id,
                            userId,
                            &field.field_value,
                            transaction,
                        )
                        .await?;
                    }
                }
                KindOfFieldType::DATETIME => {
                    if !field.field_value.is_null() {
                        *affectedRows += super::Entities::DatetimeValue::SetDatetimeValue(
                            &formValueId,
                            &field.field_id,
                            userId,
                            &field.field_value,
                            transaction,
                        )
                        .await?;
                    }
                }
                KindOfFieldType::BOOL => {
                    if !field.field_value.is_null() {
                        *affectedRows += super::Entities::BooleanValue::SetBoolValue(
                            &formValueId,
                            &field.field_id,
                            userId,
                            &field.field_value,
                            transaction,
                        )
                        .await?;
                    }
                }
                KindOfFieldType::FLOAT => {
                    if !field.field_value.is_null() {
                        *affectedRows += super::Entities::NumberValue::SetFloatValue(
                            &formValueId,
                            &field.field_id,
                            userId,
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

    Ok(*affectedRows)
}

pub(crate) async fn InsertOrUpdateForm(
    username: &str,
    expressions: &Vec<String>,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let userExpression = GetQueryExpression(&QueryType::QueryUser.to_string()).unwrap();
    let user = fetchData::<DBUser>(&userExpression, &[&username.to_string()], transaction)?;

    let ref userId = user.first().unwrap().id;
    let ref mut affectedRows = 0;
    let ref mut formvaluesExpression = String::default();
    let ref mut insertprocessvaluesExpression = String::default();
    let ref mut updateprocessvaluesExpression = String::default();

    let firstOption = expressions[0].split_once(':');
    let first = firstOption.as_ref().unwrap();
    let sqlScripts: Vec<_> = first.1.split(':').collect();

    for expression in sqlScripts.iter() {
        let expressionEnum = expression.parse::<WriteToDBType>();
        if let Ok(expr) = expressionEnum {
            match expr {
                WriteToDBType::InsertProcessValues => {
                    *insertprocessvaluesExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::UpdateProcessValues => {
                    *updateprocessvaluesExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertOrUpdateFormValues => {
                    *formvaluesExpression = GetWriteExpression(expression).unwrap();
                }
                _ => unimplemented!(),
            }
        }
    }

    let paramStr = first.0.trim().to_string();
    let params: Vec<_> = paramStr.split(';').collect();
    if 5 == params.len() {
        let isNew = params[0].trim().to_lowercase().parse::<bool>().unwrap();
        let ref mut processValueId = params[1].trim().to_lowercase().to_string();
        let ref mut patientId = params[2].trim().to_lowercase().to_string();
        let ref mut processId = params[3].trim().to_lowercase().to_string();
        let encodedJson = general_purpose::STANDARD.decode(&params[4].to_string());
        if let Ok(decodedJson) = encodedJson {
            let json = String::from_utf8(decodedJson).unwrap();
            let formResult = serde_json::from_str::<Form>(&json);
            if let Ok(form) = formResult.as_ref() {
                if isNew {
                    let transactionResult = executeAsync(
                        &insertprocessvaluesExpression,
                        &[processValueId, patientId, processId, &1, userId],
                        transaction,
                    )
                    .await?;
                    *affectedRows = transactionResult.rows_affected();
                } else {
                    let expression = GetQueryExpression(
                        &QueryType::QueryProcessValueIdByPatientIdAndProcessIdResultData
                            .to_string(),
                    )
                    .unwrap();
                    let processValueIdResults = fetchDataAsync::<
                        ProcessValueIdByPatientIdAndProcessIdResultData,
                    >(
                        &expression, &[patientId, processId], transaction
                    )
                    .await?;
                    let foundProcessValueIdOption = processValueIdResults
                        .iter()
                        .enumerate()
                        .find(|s| s.1.id.eq(processValueId));
                    if let Some(foundProcessValueId) = foundProcessValueIdOption {
                        *processValueId = foundProcessValueId.1.id.clone();
                        *patientId = foundProcessValueId.1.patientId.clone();
                        *processId = foundProcessValueId.1.processId.clone();

                        let transactionResult = executeAsync(
                            &updateprocessvaluesExpression,
                            &[
                                processValueId,
                                patientId,
                                processId,
                                &(form.form_position + 1),
                            ],
                            transaction,
                        )
                        .await?;
                        *affectedRows = transactionResult.rows_affected();
                    }
                }

                SaveForm(
                    form,
                    userId,
                    processValueId,
                    patientId,
                    formvaluesExpression,
                    affectedRows,
                    transaction,
                )
                .await?;
            }
        }
    }

    Ok(*affectedRows)
}
