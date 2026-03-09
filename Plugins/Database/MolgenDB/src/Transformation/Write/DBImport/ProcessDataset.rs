//! This module provides functionality for importing and processing datasets into a database,
//! specifically for the MolgenDB plugin. It handles the creation and updating of processes,
//! forms, fields, and their associated values, supporting both analysis and non-analysis database
//! features via conditional compilation.
//!
//! # Main Functions
//!
//! - `ImportProcessDataset`: Entry point for importing a process dataset from JSON, handling all
//!   related inserts and updates for processes, forms, fields, and values.
//! - `InsertDataset`: Orchestrates the insertion of a process and its forms, fields, and values.
//! - `InsertForms`: Inserts forms and their relationships to processes, including form values and fields.
//! - `InsertFields`: Inserts fields for a form, including enum options and form-field relationships.
//! - `InsertValues`: Inserts or updates values for fields in a form, supporting multiple field types
//!   (enum, string, form, date, datetime, boolean, integer, float).
//! - `FetchFormValueData`: Retrieves or creates form value data for a given form and process context.
//! - `InsertOrUpdateProcess`: Ensures a process exists in the database, inserting or updating as needed.
//!
//! # Conditional Compilation
//!
//! - The module supports both analysis and non-analysis database features via the `analysis_db` and
//!   `no_analysis_db` features, providing different implementations of value insertion logic.
//!
//! # Error Handling
//!
//! - Errors during insertion or update operations are propagated using `anyhow::Result` and
//!   `WeldsError`, with detailed logging for failed value assignments.
//!
//! # Dependencies
//!
//! - Relies on external crates such as `chrono`, `serde`, `uuid`, and `welds` for date/time handling,
//!   serialization, unique ID generation, and database operations.
//!
//! # Usage
//!
//! Typical usage involves calling `ImportProcessDataset` with the appropriate JSON input and SQL
//! expressions, which will handle the full import workflow for a process dataset.
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    InternalData::{
        KindOfFieldType,
        Scheme::{
            FieldIdByFieldNameResultData, FormIdByFormNameResultData, FormValueIdResultData,
            ProcessIdByProcessNameResultData, ProcessValueIdByPatientIdAndProcessIdResultData,
            ProcessformByIdResultData,
        },
    },
    Transformation::Write::{
        DBImport::{ImportEnumOptions, ImportFieldOptions},
        Entities::{
            BooleanValue::{InvalidateBooleanValue, SetBoolValue},
            DatetimeValue::{InvalidateDatetimeValue, SetDateValue, SetDatetimeValue},
            EnumValue::{InvalidateEnumValue, SetEnumValue},
            //FormFormValue::{InvalidateFormFormValue, SetFormFormValue},
            NumberValue::{InvalidateNumberValue, SetFloatValue, SetIntValue},
            TextValue::{InvalidateTextValue, SetTextValue},
        },
    },
};
use chrono::{NaiveDateTime, Timelike};
use serde::{Deserialize, Serialize};
#[cfg(feature = "analysis_db")]
use serde_json::Value;
use uuid::Uuid;
use welds::{state::DbState, Client, WeldsError};
use Common::Database::MsSqlWorker::{executeAsync, fetchDataAsync};
use Entities::Data::{
    FieldCore::{EnumOption, FieldOption},
    FormCore::Form,
    ProcessCore::Process,
};
use Infrastructure::Datasource::QueryType;

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Dataset {
    #[serde(rename = "process")]
    pub process: Process,
}

fn CreateFormValueTuples(
    data: &DbState<FormValueIdResultData>,
) -> (String, (String, (NaiveDateTime, NaiveDateTime))) {
    (
        data.id.clone(),
        (data.createdBy.clone(), (data.createdAt, data.changedAt)),
    )
}

pub(crate) fn FetchFormValueId(
    data: &(String, (String, (NaiveDateTime, NaiveDateTime))),
) -> String {
    data.0.clone()
}

#[cfg(feature = "analysis_db")]
pub(crate) fn FetchFormValueCreatedBy(
    data: &(String, (String, (NaiveDateTime, NaiveDateTime))),
) -> String {
    data.1 .0.clone()
}

#[cfg(feature = "analysis_db")]
pub(crate) fn FetchFormValueCreatedAt(
    data: &(String, (String, (NaiveDateTime, NaiveDateTime))),
) -> NaiveDateTime {
    data.1 .1 .0
}

#[cfg(feature = "analysis_db")]
pub(crate) fn FetchFormValueChangedAt(
    data: &(String, (String, (NaiveDateTime, NaiveDateTime))),
) -> NaiveDateTime {
    data.1 .1 .1
}

pub(crate) async fn FetchFormValueData(
    new: bool,
    loading: bool,
    affectedRows: &mut u64,
    formId: &String,
    formPosition: i32,
    userId: &String,
    processId: &mut String,
    patientId: &mut String,
    processValueId: &mut String,
    insertFormvaluesExpression: &str,
    insertProcessValuesExpression: &str,
    updateProcessValuesExpression: &str,
    transaction: &dyn Client,
) -> anyhow::Result<(String, (String, (NaiveDateTime, NaiveDateTime))), WeldsError> {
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
    let isNew = new || foundProcessValueIdOption.is_none();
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
            insertProcessValuesExpression,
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
                let currentStep = formPosition + 1;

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
            insertFormvaluesExpression,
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

    let resultData = formValueIdResult.first().unwrap();
    Ok(CreateFormValueTuples(resultData))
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
    insertFieldOptionExpression: &str,
    insertFormFieldExpression: &str,
    insertFormValuesExpression: &str,
    insertFormFormValuesExpression: &str,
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
        insertFieldOptionExpression,
        insertFormFieldExpression,
        insertFormValuesExpression,
        insertFormFormValuesExpression,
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
    insertFieldOptionExpression: &str,
    insertFormFieldExpression: &str,
    insertFormValuesExpression: &str,
    insertFormFormValuesExpression: &str,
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

        let active = match form.active {
            Some(a) => a,
            None => {
                form.active = Some(true);
                true
            }
        };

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
                &active,
                userId,
            ],
            transaction,
        )
        .await?;
        *affectedRows += transactionResult.rows_affected();

        let ref formValueData = FetchFormValueData(
            new,
            loading,
            affectedRows,
            formId,
            formPosition,
            userId,
            processId,
            patientId,
            processValueId,
            insertFormValuesExpression,
            insertProcessValuesExpression,
            updateProcessValuesExpression,
            transaction,
        )
        .await?;

        let ref formValueId = FetchFormValueId(formValueData);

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
                &[processId, formId, &formPosition, &active, userId],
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
            insertFieldOptionExpression,
            insertFormFieldExpression,
            transaction,
        )
        .await?;

        InsertValues(
            loading, // Indicates if value inserting based on loader
            &mut hasErrors,
            form,
            userId,
            patientId,
            processValueId,
            formValueId,
            insertFormFormValuesExpression,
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
    insertFieldOptionExpression: &str,
    insertFormFieldExpression: &str,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut fieldPosition = 0;
    let mut fieldMandatory: bool = false;
    let mut enumOptions: Option<Vec<EnumOption>> = None;
    let mut fieldOptions: Option<Vec<FieldOption>> = None;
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
        }
        if field.field_options.is_some() {
            fieldOptions = field.field_options.clone();
        }
        if field.field_mandatory.is_some() {
            fieldMandatory = field.field_mandatory.unwrap();
        }

        let active = match field.active {
            Some(a) => a,
            None => {
                field.active = Some(true);
                true
            }
        };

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
                &active,
                userId,
            ],
            transaction,
        )
        .await?;
        *affectedRows += transactionResult.rows_affected();

        let fieldEnumTypeResult = fieldType.to_uppercase().parse::<KindOfFieldType>();
        if let Ok(fieldEnumType) = fieldEnumTypeResult {
            match fieldEnumType {
                KindOfFieldType::ENUM => {
                    *affectedRows += ImportEnumOptions(
                        insertEnumOptionExpression,
                        fieldId,
                        formId,
                        userId,
                        enumOptions.as_mut(),
                        transaction,
                    )
                    .await?;
                }
                KindOfFieldType::FORM => {
                    *affectedRows += ImportFieldOptions(
                        insertFieldOptionExpression,
                        fieldId,
                        formId,
                        userId,
                        fieldOptions.as_mut(),
                        transaction,
                    )
                    .await?;
                }
                _ => {}
            }
        }
        let transactionResult = executeAsync(
            insertFormFieldExpression,
            &[
                formId,
                fieldId,
                &fieldMandatory,
                &fieldPosition,
                &active,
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

#[cfg(feature = "analysis_db")]
pub(crate) async fn InsertValues(
    loading: bool,
    hasErrors: &mut bool,
    form: &Form,
    userId: &String,
    patientId: &mut String,
    processValueId: &String,
    formValueId: &String,
    insertFormFormValuesExpression: &str,
    affectedRows: &mut u64,
    transaction: &dyn Client,
) -> anyhow::Result<Vec<((String, String), (Option<String>, (String, Value)))>, WeldsError> {
    // get the form value id of the form values mapping table
    let formId = form.form_id.as_ref().unwrap();

    let mut formIds = Vec::new();
    let fields = form.form_fields.as_ref().unwrap();
    for field in fields.iter() {
        let fieldId = field.field_id.as_ref().unwrap();
        let fieldTypeResult = field.field_type.to_uppercase().parse::<KindOfFieldType>();
        if let Ok(fieldType) = fieldTypeResult {
            let mut readFormValueId = None;
            let mut shouldSetupValue = !loading;
            if fieldType == KindOfFieldType::FORM {
                *affectedRows += super::InsertFormFormValues(
                    patientId,
                    processValueId,
                    formValueId,
                    field,
                    insertFormFormValuesExpression,
                    userId,
                    transaction,
                )
                .await?;
            }
            match fieldType {
                KindOfFieldType::ENUM => {
                    if loading {
                        shouldSetupValue =
                            crate::Transformation::Query::Entities::EnumValue::GetEnumValueAsId(
                                fieldId,
                                &patientId,
                                &processValueId,
                                &formId,
                                &mut readFormValueId,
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
                            if crate::Transformation::Query::Entities::EnumValue::GetEnumValueAsId(
                                fieldId,
                                &patientId,
                                &processValueId,
                                &formId,
                                &mut readFormValueId,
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
                            } else {
                                formIds.push((
                                    (fieldId.clone(), field.field_name.clone()),
                                    (
                                        readFormValueId.clone(),
                                        ("enum_values".to_string(), field.field_value.clone()),
                                    ),
                                ));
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
                                &mut readFormValueId,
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
                                &mut readFormValueId,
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
                            } else {
                                formIds.push((
                                    (fieldId.clone(), field.field_name.clone()),
                                    (
                                        readFormValueId.clone(),
                                        ("text_values".to_string(), field.field_value.clone()),
                                    ),
                                ));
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
                                &mut readFormValueId,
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
                                &mut readFormValueId,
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
                            } else {
                                formIds.push((
                                    (fieldId.clone(), field.field_name.clone()),
                                    (
                                        readFormValueId.clone(),
                                        ("datetime_values".to_string(), field.field_value.clone()),
                                    ),
                                ));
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
                            &mut readFormValueId,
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
                                &mut readFormValueId,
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
                            } else {
                                formIds.push((
                                    (fieldId.clone(), field.field_name.clone()),
                                    (readFormValueId.clone(), ("datetime_values".to_string(), field.field_value.clone())),
                                ));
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
                                &mut readFormValueId,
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
                                &mut readFormValueId,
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
                            } else {
                                formIds.push((
                                    (fieldId.clone(), field.field_name.clone()),
                                    (
                                        readFormValueId.clone(),
                                        ("boolean_values".to_string(), field.field_value.clone()),
                                    ),
                                ));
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
                                &mut readFormValueId,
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
                                &mut readFormValueId,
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
                            } else {
                                formIds.push((
                                    (fieldId.clone(), field.field_name.clone()),
                                    (
                                        readFormValueId.clone(),
                                        ("number_values".to_string(), field.field_value.clone()),
                                    ),
                                ));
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
                                &mut readFormValueId,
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
                                &mut readFormValueId,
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
                            } else {
                                formIds.push((
                                    (fieldId.clone(), field.field_name.clone()),
                                    (
                                        readFormValueId.clone(),
                                        ("number_values".to_string(), field.field_value.clone()),
                                    ),
                                ));
                            }
                        } else {
                            *affectedRows +=
                                InvalidateNumberValue(&formValueId, fieldId, userId, transaction)
                                    .await?;
                        }
                    }
                }
                KindOfFieldType::FORM => {
                    // form values are handled in InsertFormFormValues function, so we can skip them here
                }
                _ => unimplemented!(),
            }
        }
    }

    Ok(formIds)
}

#[cfg(feature = "no_analysis_db")]
pub(crate) async fn InsertValues(
    loading: bool,
    hasErrors: &mut bool,
    form: &Form,
    userId: &String,
    patientId: &mut String,
    processValueId: &String,
    formValueId: &String,
    insertFormFormValuesExpression: &str,
    affectedRows: &mut u64,
    transaction: &dyn Client,
) -> anyhow::Result<(), WeldsError> {
    // get the form value id of the form values mapping table
    let formId = form.form_id.as_ref().unwrap();

    let fields = form.form_fields.as_ref().unwrap();
    for field in fields.iter() {
        let fieldId = field.field_id.as_ref().unwrap();
        let fieldTypeResult = field.field_type.to_uppercase().parse::<KindOfFieldType>();
        if let Ok(fieldType) = fieldTypeResult {
            let mut shouldSetupValue = !loading;
            if fieldType == KindOfFieldType::FORM {
                *affectedRows += super::InsertFormFormValues(
                    patientId,
                    processValueId,
                    formValueId,
                    field,
                    insertFormFormValuesExpression,
                    userId,
                    transaction,
                )
                .await?;
            }

            match fieldType {
                KindOfFieldType::ENUM => {
                    if loading {
                        shouldSetupValue =
                            crate::Transformation::Query::Entities::EnumValue::GetEnumValueAsId(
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
                            if crate::Transformation::Query::Entities::EnumValue::GetEnumValueAsId(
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
                KindOfFieldType::FORM => {
                    // form values are handled in InsertFormFormValues function, so we can skip them here
                }
                _ => unimplemented!(),
            }
        }
    }

    Ok(())
}

pub(crate) async fn ImportProcessDataset(
    json: &str,
    patientId: &mut String,
    userId: &String,
    insertProcessExpression: &str,
    insertFormExpression: &str,
    insertProcessFormsExpression: &str,
    insertFieldExpression: &str,
    insertEnumOptionExpression: &str,
    insertFieldOptionExpression: &str,
    insertFormFieldExpression: &str,
    insertFormValuesExpression: &str,
    insertFormFormValuesExpression: &str,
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
            insertFieldOptionExpression,
            insertFormFieldExpression,
            insertFormValuesExpression,
            insertFormFormValuesExpression,
            insertprocessValuesExpression,
            updateprocessValuesExpression,
            transaction,
        )
        .await?;
    }

    return Ok(*affectedRows);
}
