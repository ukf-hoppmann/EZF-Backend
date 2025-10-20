/// Handles the insertion and loading of process datasets into the database, including related forms, fields, and values.
///
/// # Modules Used
/// - `DataAccess::SqlScripts::GetQueryExpression`: Retrieves SQL query expressions.
/// - `InternalData::KindOfFieldType`: Enum for field types.
/// - `InternalData::Scheme`: Data structures for process, form, and field IDs.
/// - `Transformation::Write::Entities`: Functions for setting various value types.
/// - `Common::Database::MsSql::ConnectionFactory`: Async database execution and fetching.
/// - `Entities::Data`: Core process and form data structures.
/// - `Infrastructure::Datasource::QueryType`: Enum for query types.
///
/// # Main Functions
/// - `InsertDataset`: Inserts a process and its related forms, fields, and values into the database.
/// - `InsertForms`: Inserts forms related to a process.
/// - `InsertFields`: Inserts fields for a form, including enum options if applicable.
/// - `InsertValues`: Inserts or updates process values and saves form values.
/// - `SaveForm`: Saves form values and delegates to appropriate value setters based on field type.
/// - `LoadProcessDataset`: Entry point for loading a process dataset from JSON, deserializing it, and inserting it into the database.
///
/// # Parameters (for main functions)
/// - `process`, `form`: Mutable references to process or form data structures.
/// - `userId`, `patientId`, `processId`, `processValueId`: Identifiers for user, patient, process, and process value.
/// - `affectedRows`: Mutable reference to track the number of affected database rows.
/// - `*_Expression`: SQL query expressions for various insert/update operations.
/// - `transaction`: Database transaction client.
///
/// # Error Handling
/// All functions return `anyhow::Result<u64, WeldsError>`, propagating errors from database operations or data parsing.
///
/// # Usage
/// Typically, call `LoadProcessDataset` with a JSON string and required parameters to insert a complete process dataset into the database.
///
/// # Notes
/// - Assumes all referenced SQL expressions and data structures are defined elsewhere.
/// - Uses async/await for all database operations.
/// - Handles different field types dynamically when saving form values.
use crate::{
    DataAccess::SqlScripts::{GetQueryExpression, GetWriteExpression},
    InternalData::{
        KindOfFieldType,
        Scheme::{
            FieldIdByFieldNameResultData, FormIdByFormNameResultData, FormValueIdResultData,
            ProcessIdByProcessNameResultData, ProcessValueIdByPatientIdAndProcessIdResultData,
            ProcessformByIdResultData,
        },
    },
    Transformation::Write::Entities::{
        BooleanValue::{InvalidateBooleanValue, SetBoolValue},
        DatetimeValue::{InvalidateDatetimeValue, SetDateValue, SetDatetimeValue},
        EnumValue::{InvalidateEnumValue, SetEnumValue},
        NumberValue::{InvalidateNumberValue, SetFloatValue, SetIntValue},
        TextValue::{InvalidateTextValue, SetTextValue},
    },
};
use chrono::Timelike;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::{executeAsync, fetchDataAsync};
use Entities::Data::{FormCore::Form, ProcessCore::Process};
use Infrastructure::Datasource::{QueryType, WriteToDBType};

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Dataset {
    #[serde(rename = "process")]
    pub process: Process,
}

pub(crate) async fn InsertOrUpdateProcess(
    process: &mut Process,
    userId: &String,
    affectedRows: &mut u64,
    insertProcessExpression: &str,
    transaction: &dyn Client,
) -> anyhow::Result<(), WeldsError> {
    let processId = process.process_id.clone();
    let processName = &process.process_name;

    let expression =
        GetQueryExpression(&QueryType::QueryProcessIdByProcessNameResultData.to_string()).unwrap();
    let mut processes = fetchDataAsync::<ProcessIdByProcessNameResultData>(
        &expression,
        &[processName],
        transaction,
    )
    .await?;

    if !processes.is_empty()
        && processId.is_some()
        && processes.first().unwrap().id != processId.as_ref().unwrap().to_lowercase()
    {
        return Err(WeldsError::InsertFailed(format!(
            "- Process name '{}' already exists with a different ID",
            processName
        )));
    } else {
        if processId.is_none() {
            process.process_id = Some(uuid::Uuid::new_v4().to_string());
        }

        let transactionResult = executeAsync(
            insertProcessExpression,
            &[process.process_id.as_ref().unwrap(), processName, userId],
            transaction,
        )
        .await?;
        *affectedRows += transactionResult.rows_affected();

        processes = fetchDataAsync::<ProcessIdByProcessNameResultData>(
            &expression,
            &[processName],
            transaction,
        )
        .await?;

        if !processes.is_empty() {
            process.process_id = Some(processes.first().unwrap().id.clone());
            return Ok(());
        }
    }

    Err(WeldsError::InsertFailed(format!(
        "- Process '{}' not found after insertion",
        processName
    )))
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
    insertFormValuesExpression: &str,
    updateFormValuesExpression: &str,
    insertProcessValuesExpression: &str,
    updateProcessValuesExpression: &str,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    InsertOrUpdateProcess(
        process,
        userId,
        affectedRows,
        insertProcessExpression,
        transaction,
    )
    .await?;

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
        insertFormValuesExpression,
        updateFormValuesExpression,
        insertProcessValuesExpression,
        updateProcessValuesExpression,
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
    insertFormvaluesExpression: &str,
    updateFormValuesExpression: &str,
    insertProcessValuesExpression: &str,
    updateProcessValuesExpression: &str,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let new = false;
    let loading = true;
    let processId = process.process_id.as_mut().unwrap();
    let mut tmpProcessValueId = Uuid::new_v4().to_string();

    let processValueId = process
        .process_value_id
        .as_mut()
        .unwrap_or(&mut tmpProcessValueId);
    for form in process.forms.as_mut().unwrap().iter_mut() {
        let ref formName = form.form_name;
        if form.form_label.is_none() {
            form.form_label = Some(formName.clone());
        }

        let active = (form.active.is_none() || form.active.unwrap()) as i32;

        let expression =
            GetQueryExpression(&QueryType::QueryFormIdByFormNameResultData.to_string()).unwrap();
        let forms =
            fetchDataAsync::<FormIdByFormNameResultData>(&expression, &[formName], transaction)
                .await?;

        if forms.is_empty() {
            form.form_id = Some(uuid::Uuid::new_v4().to_string());
            let transactionResult = executeAsync(
                insertFormExpression,
                &[
                    form.form_id.as_ref().unwrap(),
                    formName,
                    form.form_label.as_ref().unwrap(),
                    userId,
                    &active,
                ],
                transaction,
            )
            .await?;
            *affectedRows += transactionResult.rows_affected();
        } else {
            form.form_id = Some(forms.first().unwrap().id.clone());
            let transactionResult = executeAsync(
                insertFormExpression,
                &[
                    form.form_id.as_ref().unwrap(),
                    formName,
                    form.form_label.as_ref().unwrap(),
                    userId,
                    &active,
                ],
                transaction,
            )
            .await?;
            *affectedRows += transactionResult.rows_affected();
        }

        let formId = form.form_id.as_ref().unwrap();
        let formPosition = form.form_position;

        let processformexpression =
            GetQueryExpression(&QueryType::QueryProcessFormByIdResultData.to_string()).unwrap();
        let processform = fetchDataAsync::<ProcessformByIdResultData>(
            &processformexpression,
            &[processId, formId, &formPosition],
            transaction,
        )
        .await?;

        let mut processformId = uuid::Uuid::new_v4().to_string();
        if !processform.is_empty() {
            processformId = processform.first().unwrap().id.clone();
        }

        let transactionResult = executeAsync(
            insertProcessFormsExpression,
            &[&processformId, processId, formId, &formPosition, userId],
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
            new,
            loading, // Indicates if value inserting based on loader
            form,
            userId,
            patientId,
            processId,
            processValueId,
            insertFormvaluesExpression,
            updateFormValuesExpression,
            insertProcessValuesExpression,
            updateProcessValuesExpression,
            affectedRows,
            transaction,
        )
        .await?;
        let expression =
            GetWriteExpression(&WriteToDBType::ActivateProcessForms.to_string()).unwrap();
        let transactionResult = executeAsync(
            &expression,
            &[&form.form_id, processId, &0, &1],
            transaction,
        )
        .await?;
        *affectedRows += transactionResult.rows_affected();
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
    let formId = form.form_id.as_ref().unwrap();

    for field in form.form_fields.as_mut().unwrap().iter_mut() {
        let fieldId;
        let fieldName = field.field_name.clone();

        let mut fieldLabel = field.field_label.clone();
        if fieldLabel.is_none() {
            fieldLabel = Some(fieldName.clone());
        }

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

        let active = (field.active.is_none() || field.active.unwrap()) as i32;

        let expression =
            GetQueryExpression(&QueryType::QueryFieldIdByFieldNameResultData.to_string()).unwrap();
        let fields = fetchDataAsync::<FieldIdByFieldNameResultData>(
            &expression,
            &[&fieldName, &fieldType],
            transaction,
        )
        .await?;

        if fields.is_empty() {
            field.field_id = Some(uuid::Uuid::new_v4().to_string());
            fieldId = field.field_id.as_ref().unwrap();
            let transactionResult = executeAsync(
                insertFieldExpression,
                &[
                    fieldId,
                    &fieldName,
                    fieldLabel.as_ref().unwrap(),
                    &fieldAbbreviation,
                    &fieldType,
                    userId,
                    &active, // active
                ],
                transaction,
            )
            .await?;
            *affectedRows += transactionResult.rows_affected();
        } else {
            field.field_id = Some(fields.first().unwrap().id.clone());
            fieldId = field.field_id.as_ref().unwrap();
            let transactionResult = executeAsync(
                insertFieldExpression,
                &[
                    fieldId,
                    &fieldName,
                    fieldLabel.as_ref().unwrap(),
                    &fieldAbbreviation,
                    &fieldType,
                    userId,
                    &active,
                ],
                transaction,
            )
            .await?;
            *affectedRows += transactionResult.rows_affected();
        }

        let fieldEnumTypeResult = fieldType.to_uppercase().parse::<KindOfFieldType>();
        if let Ok(fieldEnumType) = fieldEnumTypeResult {
            match fieldEnumType {
                KindOfFieldType::ENUM => {
                    if let Some(enums) = enumValues.as_ref() {
                        let mut enumPosition = 0;
                        for enumOption in enums.iter() {
                            let transactionResult = executeAsync(
                                insertEnumOptionExpression,
                                &[fieldId, enumOption, &enumPosition, userId],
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
            &[formId, fieldId, &fieldMandatory, &fieldPosition, userId],
            transaction,
        )
        .await?;
        *affectedRows += transactionResult.rows_affected();
        fieldPosition += 1;
    }

    Ok(*affectedRows)
}

pub(crate) async fn InsertValues(
    new: bool,
    loading: bool,
    form: &Form,
    userId: &String,
    patientId: &mut String,
    processId: &mut String,
    processValueId: &mut String,
    insertFormValuesExpression: &str,
    updateFormValuesExpression: &str,
    insertProcessValuesExpression: &str,
    updateProcessValuesExpression: &str,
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

    let ref mut created_at = None;
    let isNew = new || processValueIdResults.is_empty();
    if isNew {
        let utc = chrono::Utc::now();
        let t = chrono::NaiveTime::from_hms_milli_opt(
            utc.hour(),
            utc.minute(),
            utc.second(),
            utc.nanosecond() / 1_000_000,
        )
        .unwrap();
        *created_at = Some(chrono::NaiveDateTime::new(utc.date_naive(), t));
        let transactionResult = executeAsync(
            &insertProcessValuesExpression,
            &[
                processValueId,
                patientId,
                processId,
                &1,
                userId,
                &created_at.unwrap(),
                &1,
            ],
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
            *created_at = Some(foundProcessValueId.1.createdAt);
            if loading {
                let currentStep = foundProcessValueId.1.currentStep;
                let transactionResult = executeAsync(
                    &updateProcessValuesExpression,
                    &[processValueId, patientId, processId, &currentStep, &1],
                    transaction,
                )
                .await?;
                *affectedRows = transactionResult.rows_affected();
            } else {
                let currentStep = form.form_position + 1;

                let transactionResult = executeAsync(
                    &updateProcessValuesExpression,
                    &[processValueId, patientId, processId, &currentStep, &1],
                    transaction,
                )
                .await?;
                *affectedRows = transactionResult.rows_affected();

                let transactionResult = executeAsync(
                    &insertProcessValuesExpression,
                    &[
                        processValueId,
                        patientId,
                        processId,
                        &currentStep,
                        userId,
                        &created_at.unwrap(),
                    ],
                    transaction,
                )
                .await?;
                *affectedRows += transactionResult.rows_affected();
            }
        }
    }

    InsertFormFieldValues(
        loading,
        form,
        userId,
        processValueId,
        patientId,
        insertFormValuesExpression,
        updateFormValuesExpression,
        affectedRows,
        transaction,
    )
    .await?; // Return 0 affected rows as a placeholder

    Ok(*affectedRows)
}

async fn InsertFormFieldValues(
    loading: bool,
    form: &Form,
    userId: &String,
    processValueId: &String,
    patientId: &mut String,
    insertFormValuesExpression: &str,
    _updateFormValuesExpression: &str,
    affectedRows: &mut u64,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    // get the form value id of the form values mapping table
    let formId = form.form_id.as_ref().unwrap();
    let expression =
        GetQueryExpression(&QueryType::QueryFormValueIdResultData.to_string()).unwrap();
    let mut formValueIdResult = fetchDataAsync::<FormValueIdResultData>(
        &expression,
        &[patientId, processValueId, formId],
        transaction,
    )
    .await?;

    let hasAdded = formValueIdResult.is_empty();
    if hasAdded {
        let transactionResult = executeAsync(
            &insertFormValuesExpression,
            &[processValueId, formId, patientId, userId, &1],
            transaction,
        )
        .await?;
        *affectedRows += transactionResult.rows_affected();

        formValueIdResult = fetchDataAsync::<FormValueIdResultData>(
            &expression,
            &[patientId, processValueId, formId],
            transaction,
        )
        .await?;
    }

    let formValueId = formValueIdResult.first().unwrap().id.clone();
    if !loading && !hasAdded {
        let transactionResult = executeAsync(
            &insertFormValuesExpression,
            &[processValueId, formId, patientId, userId, &0],
            transaction,
        )
        .await?;
        *affectedRows += transactionResult.rows_affected();
    }

    let fields = form.form_fields.as_ref().unwrap();
    for field in fields.iter() {
        let fieldId = field.field_id.as_ref().unwrap();
        let fieldEnumTypeResult = field.field_type.to_uppercase().parse::<KindOfFieldType>();
        if let Ok(fieldEnumType) = fieldEnumTypeResult {
            match fieldEnumType {
                KindOfFieldType::ENUM => {
                    if !field.field_value.is_null() {
                        *affectedRows += SetEnumValue(
                            patientId,
                            processValueId,
                            formId,
                            &formValueId,
                            fieldId,
                            userId,
                            &field.field_value,
                            transaction,
                        )
                        .await?;
                    } else {
                        *affectedRows += InvalidateEnumValue(
                            patientId,
                            processValueId,
                            formId,
                            &formValueId,
                            fieldId,
                            transaction,
                        )
                        .await?;
                    }
                }
                KindOfFieldType::STR => {
                    if !field.field_value.is_null()
                        && !field.field_value.as_str().unwrap().is_empty()
                    {
                        *affectedRows += SetTextValue(
                            &formValueId,
                            fieldId,
                            userId,
                            &field.field_value,
                            transaction,
                        )
                        .await?;
                    } else {
                        *affectedRows +=
                            InvalidateTextValue(&formValueId, fieldId, transaction).await?;
                    }
                }
                KindOfFieldType::DATE => {
                    if !field.field_value.is_null() {
                        *affectedRows += SetDateValue(
                            &formValueId,
                            fieldId,
                            userId,
                            &field.field_value,
                            transaction,
                        )
                        .await?;
                    } else {
                        *affectedRows +=
                            InvalidateDatetimeValue(&formValueId, fieldId, transaction).await?;
                    }
                }
                KindOfFieldType::DATETIME => {
                    if !field.field_value.is_null() {
                        *affectedRows += SetDatetimeValue(
                            &formValueId,
                            fieldId,
                            userId,
                            &field.field_value,
                            transaction,
                        )
                        .await?;
                    } else {
                        *affectedRows +=
                            InvalidateDatetimeValue(&formValueId, fieldId, transaction).await?;
                    }
                }
                KindOfFieldType::BOOL => {
                    if !field.field_value.is_null() {
                        *affectedRows += SetBoolValue(
                            &formValueId,
                            fieldId,
                            userId,
                            &field.field_value,
                            transaction,
                        )
                        .await?;
                    } else {
                        *affectedRows +=
                            InvalidateBooleanValue(&formValueId, fieldId, transaction).await?;
                    }
                }
                KindOfFieldType::INTEGER => {
                    if !field.field_value.is_null() {
                        *affectedRows += SetIntValue(
                            &formValueId,
                            fieldId,
                            userId,
                            &field.field_value,
                            transaction,
                        )
                        .await?;
                    } else {
                        *affectedRows +=
                            InvalidateNumberValue(&formValueId, fieldId, transaction).await?;
                    }
                }
                KindOfFieldType::FLOAT => {
                    if !field.field_value.is_null() {
                        *affectedRows += SetFloatValue(
                            &formValueId,
                            fieldId,
                            userId,
                            &field.field_value,
                            transaction,
                        )
                        .await?;
                    } else {
                        *affectedRows +=
                            InvalidateNumberValue(&formValueId, fieldId, transaction).await?;
                    }
                }
                _ => unreachable!(),
            }
        }
    }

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
    insertFormValuesExpression: &str,
    updateFormValuesExpression: &str,
    insertprocessValuesExpression: &str,
    updateprocessValuesExpression: &str,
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
            insertFormValuesExpression,
            updateFormValuesExpression,
            insertprocessValuesExpression,
            updateprocessValuesExpression,
            transaction,
        )
        .await?;
        return Ok(*affectedRows);
    } else if let Err(e) = datasetResult {
        return Err(WeldsError::InsertFailed(format!("- {}", e)));
    }

    Err(WeldsError::InsertFailed("- Fatal error".to_string()))
}
