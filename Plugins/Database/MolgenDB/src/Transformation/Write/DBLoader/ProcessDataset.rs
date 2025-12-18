/// Handles the insertion or update of process datasets into the database, including related forms, fields, and values.
///
/// # Modules and Dependencies
/// - Uses various internal modules for data access, entity manipulation, and database operations.
/// - Relies on asynchronous database queries and transactions via the `welds` crate.
///
/// # Main Functions
/// - `InsertOrUpdateProcess`: Inserts a new process or updates an existing one based on process name and ID uniqueness.
/// - `InsertDataset`: Orchestrates the insertion of a process and its associated forms and values.
/// - `InsertForms`: Inserts forms related to a process, ensuring form uniqueness and linking forms to processes.
/// - `InsertFields`: Inserts fields for a form, handling field types, mandatory status, and enum options.
/// - `InsertValues`: Inserts or updates process values, managing creation timestamps and step progression.
/// - `InsertFormFieldValues`: Inserts or updates values for each field in a form, handling different field types and value invalidation.
/// - `LoadProcessDataset`: Entry point for loading a process dataset from a JSON string, deserializing it, and triggering the insertion workflow.
///
/// # Error Handling
/// - Uses `anyhow::Result` and custom `WeldsError` for error propagation.
/// - Returns detailed error messages for failed insertions or data inconsistencies.
///
/// # Parameters (for main entry points)
/// - `json`: JSON string representing the dataset to load.
/// - `patientId`: Mutable reference to the patient ID.
/// - `userId`: Reference to the user ID performing the operation.
/// - `insert*Expression`: SQL expressions for various insert operations.
/// - `update*Expression`: SQL expressions for various update operations.
/// - `affectedRows`: Mutable reference to track the number of affected rows.
/// - `transaction`: Database transaction client.
///
/// # Data Flow
/// 1. Deserialize the input JSON into a `Dataset`.
/// 2. Insert or update the process.
/// 3. Insert associated forms, fields, and enum options.
/// 4. Insert or update process and form values, handling all supported field types.
/// 5. Track affected rows and propagate errors as needed.
///
/// # Notes
/// - Ensures uniqueness of process and form names.
/// - Handles both new and existing records, supporting upserts.
/// - Supports all major field types, including ENUM, STR, DATE, DATETIME, BOOL, INTEGER, and FLOAT.
/// - Designed for use within a transactional context to ensure data consistency.
///
/// # Returns
/// - The number of affected rows on success.
/// - A `WeldsError` on failure.
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    InternalData::{
        KindOfFieldType,
        Scheme::{
            EnumOptionsResultData, FieldIdByFieldNameResultData, FormIdByFormNameResultData,
            FormValueIdResultData, ProcessIdByProcessNameResultData,
            ProcessValueIdByPatientIdAndProcessIdResultData, ProcessformByIdResultData,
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
use Entities::Data::{FieldCore::EnumOption, FormCore::Form, ProcessCore::Process};
use Infrastructure::Datasource::QueryType;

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
    let processId = process.process_id.as_ref();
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
        && processes.first().unwrap().id != processId.unwrap().to_lowercase()
    {
        return Err(WeldsError::InsertFailed(format!(
            "- Process name '{}' already exists with a different ID",
            processName
        )));
    } else {
        if processes.is_empty() {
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
        }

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
    let mut hasErrors = false;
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
            if form.form_id.is_none() {
                form.form_id = Some(uuid::Uuid::new_v4().to_string());
            }
        } else {
            form.form_id = Some(forms.first().unwrap().id.clone());
        }

        let formId = form.form_id.as_ref().unwrap();
        let formPosition = form.form_position;

        let transactionResult = executeAsync(
            insertFormExpression,
            &[
                formId,
                formName,
                form.form_label.as_ref().unwrap(),
                userId,
                &active,
            ],
            transaction,
        )
        .await?;
        *affectedRows += transactionResult.rows_affected();

        let processformexpression =
            GetQueryExpression(&QueryType::QueryProcessFormByIdResultData.to_string()).unwrap();
        let processform = fetchDataAsync::<ProcessformByIdResultData>(
            &processformexpression,
            &[processId, formId, &formPosition],
            transaction,
        )
        .await?;

        if processform.is_empty() {
            let transactionResult = executeAsync(
                insertProcessFormsExpression,
                &[processId, formId, &formPosition, userId],
                transaction,
            )
            .await?;
            *affectedRows += transactionResult.rows_affected();
        }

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
            &mut hasErrors,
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
    }

    if hasErrors {
        return Err(WeldsError::InsertFailed(
            "- One or more field values could not be set due loading data".to_string(),
        ));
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
    let mut enumOptions: Option<Vec<EnumOption>> = None;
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
        if field.enum_options.is_some() {
            enumOptions = field.enum_options.clone();
            // GKO for compatbility fill enum_values as well
            field.enum_values = Some(
                enumOptions
                    .as_ref()
                    .unwrap()
                    .iter()
                    .enumerate()
                    .map(|s| s.1.option.clone())
                    .collect::<Vec<String>>(),
            );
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
            if field.field_id.is_none() {
                field.field_id = Some(uuid::Uuid::new_v4().to_string());
            }
        } else {
            field.field_id = Some(fields.first().unwrap().id.clone());
        }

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

        let fieldEnumTypeResult = fieldType.to_uppercase().parse::<KindOfFieldType>();
        if let Ok(fieldEnumType) = fieldEnumTypeResult {
            match fieldEnumType {
                KindOfFieldType::ENUM => {
                    if let Some(enums) = enumOptions.as_ref() {
                        let expression =
                            GetQueryExpression(&QueryType::QueryEnumOptionsResultData.to_string())
                                .unwrap();
                        let optionResult = fetchDataAsync::<EnumOptionsResultData>(
                            &expression,
                            &[fieldId, formId],
                            transaction,
                        )
                        .await?;
                        for enumOption in enums.iter() {
                            let enumOptionId;
                            let foundEnumOptionId = optionResult
                                .iter()
                                .find(|s| s.enum_option.eq(&enumOption.option));
                            if foundEnumOptionId.is_none() {
                                if enumOption.id.is_none() {
                                    enumOptionId = Some(uuid::Uuid::new_v4().to_string());
                                } else {
                                    enumOptionId = enumOption.id.clone();
                                }
                            } else {
                                enumOptionId = Some(foundEnumOptionId.unwrap().id.clone());
                            }

                            let transactionResult = executeAsync(
                                insertEnumOptionExpression,
                                &[
                                    enumOptionId.as_ref().unwrap(),
                                    fieldId,
                                    &enumOption.option,
                                    enumOption.position.as_ref().unwrap(),
                                    userId,
                                ],
                                transaction,
                            )
                            .await?;
                            *affectedRows += transactionResult.rows_affected();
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
    hasErrors: &mut bool,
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

    let foundProcessValueIdOption = processValueIdResults
        .iter()
        .enumerate()
        .find(|s| s.1.id.eq(processValueId));
    if let Some(foundProcessValueId) = foundProcessValueIdOption {
        *processValueId = foundProcessValueId.1.id.clone();
    }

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
                &1, // current step
                userId,
                &created_at.unwrap(),
            ],
            transaction,
        )
        .await?;
        *affectedRows = transactionResult.rows_affected();
        let processValueIdResults =
            fetchDataAsync::<ProcessValueIdByPatientIdAndProcessIdResultData>(
                &expression,
                &[patientId, processId],
                transaction,
            )
            .await?;
        let foundProcessValueIdOption = processValueIdResults
            .iter()
            .enumerate()
            .find(|s| s.1.id.eq(processValueId));
        if let Some(foundProcessValueId) = foundProcessValueIdOption {
            *processValueId = foundProcessValueId.1.id.clone();
        }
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
                    &[processValueId, patientId, processId, &currentStep],
                    transaction,
                )
                .await?;
                *affectedRows = transactionResult.rows_affected();
            } else {
                let currentStep = form.form_position + 1;

                let transactionResult = executeAsync(
                    &updateProcessValuesExpression,
                    &[processValueId, patientId, processId, &currentStep],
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
        hasErrors,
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
    hasErrors: &mut bool,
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

    if formValueIdResult.is_empty() {
        let transactionResult = executeAsync(
            &insertFormValuesExpression,
            &[processValueId, formId, patientId, userId],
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

    Common::Logging::Logger::Log::Dump(
        "Form value ID obtained: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&formValueId],
    );

    let fields = form.form_fields.as_ref().unwrap();
    for field in fields.iter() {
        let fieldId = field.field_id.as_ref().unwrap();
        let fieldEnumTypeResult = field.field_type.to_uppercase().parse::<KindOfFieldType>();
        if let Ok(fieldEnumType) = fieldEnumTypeResult {
            let mut shouldSetupValue = !loading;
            match fieldEnumType {
                KindOfFieldType::ENUM => {
                    if loading {
                        shouldSetupValue =
                            crate::Transformation::Query::Entities::EnumValue::GetEnumValue(
                                fieldId,
                                &patientId,
                                &processValueId,
                                &formId,
                                transaction,
                            )
                            .await?
                            .is_null();
                    }

                    if shouldSetupValue {
                        if !field.field_value.is_null() {
                            *affectedRows += SetEnumValue(
                                &formValueId,
                                fieldId,
                                userId,
                                &field.field_value,
                                transaction,
                            )
                            .await?;
                            if crate::Transformation::Query::Entities::EnumValue::GetEnumValue(
                                fieldId,
                                &patientId,
                                &processValueId,
                                &formId,
                                transaction,
                            )
                            .await?
                            .is_null()
                            {
                                *hasErrors = true;
                                let msg = format!(
                                    "Enum id {} invalid and enum value was not set for field ID: {}",
                                    field.field_value.to_string(),
                                    fieldId
                                );
                                Common::Logging::Logger::Log::Dump(
                                    "{}",
                                    Common::Logging::LogConstants::LOGGERDEF,
                                    log::LevelFilter::Warn,
                                    &[&msg],
                                );
                            }
                        } else {
                            *affectedRows +=
                                InvalidateEnumValue(&formValueId, fieldId, userId, transaction)
                                    .await?;
                        }
                    }
                }
                KindOfFieldType::STR => {
                    if loading {
                        shouldSetupValue =
                            crate::Transformation::Query::Entities::TextValue::GetTextValue(
                                fieldId,
                                &patientId,
                                &processValueId,
                                &formId,
                                transaction,
                            )
                            .await?
                            .is_null();
                    }

                    if shouldSetupValue {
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
                            if crate::Transformation::Query::Entities::TextValue::GetTextValue(
                                fieldId,
                                &patientId,
                                &processValueId,
                                &formId,
                                transaction,
                            )
                            .await?
                            .is_null()
                            {
                                *hasErrors = true;
                                let msg = format!(
                                    "Text value {} was not set for field ID: {}",
                                    field.field_value.to_string(),
                                    fieldId
                                );
                                Common::Logging::Logger::Log::Dump(
                                    "{}",
                                    Common::Logging::LogConstants::LOGGERDEF,
                                    log::LevelFilter::Warn,
                                    &[&msg],
                                );
                            }
                        } else {
                            *affectedRows +=
                                InvalidateTextValue(&formValueId, fieldId, userId, transaction)
                                    .await?;
                        }
                    }
                }
                KindOfFieldType::DATE => {
                    if loading {
                        shouldSetupValue =
                            crate::Transformation::Query::Entities::DatetimeValue::GetDateValue(
                                fieldId,
                                &patientId,
                                &processValueId,
                                &formId,
                                transaction,
                            )
                            .await?
                            .is_null();
                    }

                    if shouldSetupValue {
                        if !field.field_value.is_null() {
                            *affectedRows += SetDateValue(
                                &formValueId,
                                fieldId,
                                userId,
                                &field.field_value,
                                transaction,
                            )
                            .await?;
                            if crate::Transformation::Query::Entities::DatetimeValue::GetDateValue(
                                fieldId,
                                &patientId,
                                &processValueId,
                                &formId,
                                transaction,
                            )
                            .await?
                            .is_null()
                            {
                                *hasErrors = true;
                                let msg = format!(
                                    "Date value {} was not set for field ID: {}",
                                    field.field_value.to_string(),
                                    fieldId
                                );
                                Common::Logging::Logger::Log::Dump(
                                    "{}",
                                    Common::Logging::LogConstants::LOGGERDEF,
                                    log::LevelFilter::Warn,
                                    &[&msg],
                                );
                            }
                        } else {
                            *affectedRows +=
                                InvalidateDatetimeValue(&formValueId, fieldId, userId, transaction)
                                    .await?;
                        }
                    }
                }
                KindOfFieldType::DATETIME => {
                    if loading {
                        shouldSetupValue = crate::Transformation::Query::Entities::DatetimeValue::GetDatetimeValue(
                            fieldId,
                            &patientId,
                            &processValueId,
                            &formId,
                            transaction,
                        )
                        .await?
                        .is_null();
                    }

                    if shouldSetupValue {
                        if !field.field_value.is_null() {
                            *affectedRows += SetDatetimeValue(
                                &formValueId,
                                fieldId,
                                userId,
                                &field.field_value,
                                transaction,
                            )
                            .await?;
                            if crate::Transformation::Query::Entities::DatetimeValue::GetDatetimeValue(
                                fieldId,
                                &patientId,
                                &processValueId,
                                &formId,
                                transaction,
                            )
                            .await?
                            .is_null()
                            {
                                *hasErrors = true;
                                let msg = format!(
                                    "Datetime value {} was not set for field ID: {}",
                                    field.field_value.to_string(),
                                    fieldId
                                );
                                Common::Logging::Logger::Log::Dump(
                                    "{}",
                                    Common::Logging::LogConstants::LOGGERDEF,
                                    log::LevelFilter::Warn,
                                    &[&msg],
                                );
                            }
                        } else {
                            *affectedRows +=
                                InvalidateDatetimeValue(&formValueId, fieldId, userId, transaction)
                                    .await?;
                        }
                    }
                }
                KindOfFieldType::BOOL => {
                    if loading {
                        shouldSetupValue =
                            crate::Transformation::Query::Entities::BooleanValue::GetBoolValue(
                                fieldId,
                                &patientId,
                                &processValueId,
                                &formId,
                                transaction,
                            )
                            .await?
                            .is_null();
                    }

                    if shouldSetupValue {
                        if !field.field_value.is_null() {
                            *affectedRows += SetBoolValue(
                                &formValueId,
                                fieldId,
                                userId,
                                &field.field_value,
                                transaction,
                            )
                            .await?;
                            if crate::Transformation::Query::Entities::BooleanValue::GetBoolValue(
                                fieldId,
                                &patientId,
                                &processValueId,
                                &formId,
                                transaction,
                            )
                            .await?
                            .is_null()
                            {
                                *hasErrors = true;
                                let msg = format!(
                                    "Boolean value {} was not set for field ID: {}",
                                    field.field_value.to_string(),
                                    fieldId
                                );
                                Common::Logging::Logger::Log::Dump(
                                    "{}",
                                    Common::Logging::LogConstants::LOGGERDEF,
                                    log::LevelFilter::Warn,
                                    &[&msg],
                                );
                            }
                        } else {
                            *affectedRows +=
                                InvalidateBooleanValue(&formValueId, fieldId, userId, transaction)
                                    .await?;
                        }
                    }
                }
                KindOfFieldType::INTEGER => {
                    if loading {
                        shouldSetupValue =
                            crate::Transformation::Query::Entities::NumberValue::GetIntValue(
                                fieldId,
                                &patientId,
                                &processValueId,
                                &formId,
                                transaction,
                            )
                            .await?
                            .is_null();
                    }

                    if shouldSetupValue {
                        if !field.field_value.is_null() {
                            *affectedRows += SetIntValue(
                                &formValueId,
                                fieldId,
                                userId,
                                &field.field_value,
                                transaction,
                            )
                            .await?;
                            if crate::Transformation::Query::Entities::NumberValue::GetIntValue(
                                fieldId,
                                &patientId,
                                &processValueId,
                                &formId,
                                transaction,
                            )
                            .await?
                            .is_null()
                            {
                                *hasErrors = true;
                                let msg = format!(
                                    "Integer value {} was not set for field ID: {}",
                                    field.field_value.to_string(),
                                    fieldId
                                );
                                Common::Logging::Logger::Log::Dump(
                                    "{}",
                                    Common::Logging::LogConstants::LOGGERDEF,
                                    log::LevelFilter::Warn,
                                    &[&msg],
                                );
                            }
                        } else {
                            *affectedRows +=
                                InvalidateNumberValue(&formValueId, fieldId, userId, transaction)
                                    .await?;
                        }
                    }
                }
                KindOfFieldType::FLOAT => {
                    if loading {
                        shouldSetupValue =
                            crate::Transformation::Query::Entities::NumberValue::GetFloatValue(
                                fieldId,
                                &patientId,
                                &processValueId,
                                &formId,
                                transaction,
                            )
                            .await?
                            .is_null();
                    }

                    if shouldSetupValue {
                        if !field.field_value.is_null() {
                            *affectedRows += SetFloatValue(
                                &formValueId,
                                fieldId,
                                userId,
                                &field.field_value,
                                transaction,
                            )
                            .await?;
                            if crate::Transformation::Query::Entities::NumberValue::GetFloatValue(
                                fieldId,
                                &patientId,
                                &processValueId,
                                &formId,
                                transaction,
                            )
                            .await?
                            .is_null()
                            {
                                *hasErrors = true;
                                let msg = format!(
                                    "Float value {} was not set for field ID: {}",
                                    field.field_value.to_string(),
                                    fieldId
                                );
                                Common::Logging::Logger::Log::Dump(
                                    "{}",
                                    Common::Logging::LogConstants::LOGGERDEF,
                                    log::LevelFilter::Warn,
                                    &[&msg],
                                );
                            }
                        } else {
                            *affectedRows +=
                                InvalidateNumberValue(&formValueId, fieldId, userId, transaction)
                                    .await?;
                        }
                    }
                }
                KindOfFieldType::Unknown => unreachable!(),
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
