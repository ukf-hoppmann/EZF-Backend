/// Loads a process dataset from a JSON string and inserts it into the database.
///
/// This function deserializes the provided JSON string into a `Dataset` struct,
/// then inserts the process, its forms, fields, and values into the database using
/// the provided SQL expressions and a database transaction. It updates the number
/// of affected rows and manages the relationships between processes, forms, fields,
/// and their values.
///
/// # Arguments
///
/// * `json` - A JSON string representing the process dataset to be loaded.
/// * `patientId` - A mutable reference to the patient ID associated with the dataset.
/// * `userId` - A reference to the user ID performing the operation.
/// * `insertProcessExpression` - SQL expression for inserting a process.
/// * `insertFormExpression` - SQL expression for inserting a form.
/// * `insertProcessFormsExpression` - SQL expression for linking a process and a form.
/// * `insertFieldExpression` - SQL expression for inserting a field.
/// * `insertEnumOptionExpression` - SQL expression for inserting enum options for fields.
/// * `insertFormFieldExpression` - SQL expression for linking a form and a field.
/// * `formvaluesExpression` - SQL expression for inserting form values.
/// * `insertprocessvaluesExpression` - SQL expression for inserting process values.
/// * `updateprocessvaluesExpression` - SQL expression for updating process values.
/// * `affectedRows` - A mutable reference to the number of affected rows (will be updated).
/// * `transaction` - A reference to the database transaction client.
///
/// # Returns
///
/// Returns a `Result` containing the total number of affected rows on success,
/// or a `WeldsError` if an error occurs during parsing or database operations.
///
/// # Errors
///
/// Returns an error if the JSON cannot be parsed or if any database operation fails.
///
/// # Example
///
/// ```rust
/// let affected_rows = 0u64;
/// let result = LoadProcessDataset(
///     json_str,
///     &mut patient_id,
///     &user_id,
///     insert_process_sql,
///     insert_form_sql,
///     insert_process_forms_sql,
///     insert_field_sql,
///     insert_enum_option_sql,
///     insert_form_field_sql,
///     form_values_sql,
///     insert_process_values_sql,
///     update_process_values_sql,
///     &mut affected_rows,
///     transaction_client,
/// ).await;
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    InternalData::{
        KindOfFieldType,
        Scheme::{
            FieldIdByFieldNameResultData, ProcessIdByProcessNameResultData,
            ProcessValueIdByPatientIdAndProcessIdResultData,
        },
    },
    Transformation::Write::FormUpdater::SaveForm,
};
use serde::{Deserialize, Serialize};
use welds::{Client, WeldsError};
use Common::Database::MsSql::ConnectionFactory::{executeAsync, fetchDataAsync};
use Entities::Data::{FormData::Form, ProcessCore::Process};
use Infrastructure::Datasource::QueryType;

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Dataset {
    #[serde(rename = "process")]
    pub process: Process,
}

async fn InsertDataset(
    process: &mut Process,
    userId: &String,
    affectedRows: &mut u64,
    patientId: &mut String,
    insertProcessExpression: &str,
    insertFormExpression: &str,
    insertProcessFormsExpression: &str,
    insertFieldExpression: &str,
    insertEnumOptionExpression: &str,
    insertFormFieldExpression: &str,
    formvaluesExpression: &str,
    insertprocessvaluesExpression: &str,
    updateprocessvaluesExpression: &str,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let processName = &process.process_name;

    let expression =
        GetQueryExpression(&QueryType::QueryProcessIdByProcessNameResultData.to_string()).unwrap();
    let mut processes = fetchDataAsync::<ProcessIdByProcessNameResultData>(
        &expression,
        &[processName],
        transaction,
    )
    .await?;

    if processes.is_empty() {
        let transactionResult =
            executeAsync(insertProcessExpression, &[processName, userId], transaction).await?;
        *affectedRows += transactionResult.rows_affected();

        processes = fetchDataAsync::<ProcessIdByProcessNameResultData>(
            &expression,
            &[processName],
            transaction,
        )
        .await?;
    }

    process.process_id = processes.first().unwrap().id.clone();
    InsertForms(
        process,
        userId,
        affectedRows,
        patientId,
        insertFormExpression,
        insertProcessFormsExpression,
        insertFieldExpression,
        insertEnumOptionExpression,
        insertFormFieldExpression,
        formvaluesExpression,
        insertprocessvaluesExpression,
        updateprocessvaluesExpression,
        transaction,
    )
    .await?;

    Ok(*affectedRows)
}

async fn InsertForms(
    process: &mut Process,
    userId: &String,
    affectedRows: &mut u64,
    patientId: &mut String,
    insertFormExpression: &str,
    insertProcessFormsExpression: &str,
    insertFieldExpression: &str,
    insertEnumOptionExpression: &str,
    insertFormFieldExpression: &str,
    formvaluesExpression: &str,
    insertprocessvaluesExpression: &str,
    updateprocessvaluesExpression: &str,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    for form in process.forms.as_mut().unwrap().iter_mut() {
        let ref mut processId = process.process_id.clone();
        let processValueId = process.process_value_id.as_mut().unwrap();
        let formid = form.form_id.clone();
        let formName = form.form_name.clone();
        let formPosition = form.form_position - 1;
        let transactionResult = executeAsync(
            insertFormExpression,
            &[&formid, &formName, userId],
            transaction,
        )
        .await?;
        *affectedRows += transactionResult.rows_affected();

        let transactionResult = executeAsync(
            insertProcessFormsExpression,
            &[processId, &formid, &formPosition, userId],
            transaction,
        )
        .await?;
        *affectedRows += transactionResult.rows_affected();

        InsertFields(
            form,
            userId,
            affectedRows,
            insertFieldExpression,
            insertEnumOptionExpression,
            insertFormFieldExpression,
            transaction,
        )
        .await?;

        InsertValues(
            form,
            userId,
            patientId,
            processId,
            processValueId,
            formvaluesExpression,
            insertprocessvaluesExpression,
            updateprocessvaluesExpression,
            affectedRows,
            transaction,
        )
        .await?;
    }

    Ok(*affectedRows)
}

async fn InsertFields(
    form: &mut Form,
    userId: &String,
    affectedRows: &mut u64,
    insertFieldExpression: &str,
    insertEnumOptionExpression: &str,
    insertFormFieldExpression: &str,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut fieldPosition = 0;
    let mut fieldMandatory: bool = false;
    let mut enumValues: Option<Vec<String>> = None;
    for field in form.form_fields.as_mut().unwrap().iter_mut() {
        let fieldName = field.field_name.clone();
        let fieldType = field.field_type.clone();
        let mut fieldAbbreviation = uuid::Uuid::new_v4().to_string();

        if field.field_abbreviation.is_some() {
            fieldAbbreviation = field.field_abbreviation.as_ref().unwrap().clone();
        }
        if field.enum_values.is_some() {
            enumValues = field.enum_values.clone();
        }
        if field.field_mandatory.is_some() {
            fieldMandatory = field.field_mandatory.unwrap();
        }

        let transactionResult = executeAsync(
            insertFieldExpression,
            &[&fieldName, &fieldAbbreviation, &fieldType, userId],
            transaction,
        )
        .await?;
        *affectedRows += transactionResult.rows_affected();
        let expression =
            GetQueryExpression(&QueryType::QueryFieldIdByFieldNameResultData.to_string()).unwrap();
        let fields = fetchDataAsync::<FieldIdByFieldNameResultData>(
            &expression,
            &[&fieldName, &fieldType],
            transaction,
        )
        .await?;
        field.field_id = fields.first().unwrap().id.clone();
        let fieldEnumTypeResult = fieldType.to_uppercase().parse::<KindOfFieldType>();
        if let Ok(fieldEnumType) = fieldEnumTypeResult {
            match fieldEnumType {
                KindOfFieldType::ENUM => {
                    if let Some(enums) = enumValues.as_ref() {
                        let mut enumPosition = 0;
                        for enumOption in enums.iter() {
                            let transactionResult = executeAsync(
                                insertEnumOptionExpression,
                                &[&field.field_id, enumOption, &enumPosition, userId],
                                transaction,
                            )
                            .await?;
                            *affectedRows += transactionResult.rows_affected();
                            enumPosition += 1;
                        }
                    }
                }
                _ => {}
            }
        }
        let transactionResult = executeAsync(
            insertFormFieldExpression,
            &[
                &form.form_id,
                &field.field_id,
                &fieldMandatory,
                &fieldPosition,
                userId,
            ],
            transaction,
        )
        .await?;
        *affectedRows += transactionResult.rows_affected();
        fieldPosition += 1;
    }

    Ok(*affectedRows)
}

async fn InsertValues(
    form: &Form,
    userId: &String,
    patientId: &mut String,
    processId: &mut String,
    processValueId: &mut String,
    formvaluesExpression: &str,
    insertprocessvaluesExpression: &str,
    updateprocessvaluesExpression: &str,
    affectedRows: &mut u64,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let expression = GetQueryExpression(
        &QueryType::QueryProcessValueIdByPatientIdAndProcessIdResultData.to_string(),
    )
    .unwrap();
    let processValueIdResults = fetchDataAsync::<ProcessValueIdByPatientIdAndProcessIdResultData>(
        &expression,
        &[patientId, processId],
        transaction,
    )
    .await?;

    let isNew = processValueIdResults.is_empty();
    if isNew {
        let transactionResult = executeAsync(
            &insertprocessvaluesExpression,
            &[processValueId, patientId, processId, &1, userId],
            transaction,
        )
        .await?;
        *affectedRows = transactionResult.rows_affected();
    } else {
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
    .await?; // Return 0 affected rows as a placeholder

    Ok(*affectedRows)
}

pub(crate) async fn LoadProcessDataset(
    json: &str,
    patientId: &mut String,
    userId: &String,
    insertProcessExpression: &str,
    insertFormExpression: &str,
    insertProcessFormsExpression: &str,
    insertFieldExpression: &str,
    insertEnumOptionExpression: &str,
    insertFormFieldExpression: &str,
    formvaluesExpression: &str,
    insertprocessvaluesExpression: &str,
    updateprocessvaluesExpression: &str,
    affectedRows: &mut u64,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut datasetResult = serde_json::from_str::<Dataset>(&json);
    if let Ok(dataset) = datasetResult.as_mut() {
        let ref mut process = dataset.process;
        InsertDataset(
            process,
            userId,
            affectedRows,
            patientId,
            insertProcessExpression,
            insertFormExpression,
            insertProcessFormsExpression,
            insertFieldExpression,
            insertEnumOptionExpression,
            insertFormFieldExpression,
            formvaluesExpression,
            insertprocessvaluesExpression,
            updateprocessvaluesExpression,
            transaction,
        )
        .await?;
        return Ok(*affectedRows);
    } else if let Err(e) = datasetResult {
        return Err(WeldsError::InsertFailed(format!(
            "Failed to parse dataset: {}",
            e
        )));
    }

    Err(WeldsError::InsertFailed(
        "Fatal error to parse process data".to_string(),
    ))
}
