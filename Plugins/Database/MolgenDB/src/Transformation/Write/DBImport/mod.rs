//! This module provides functions for importing and managing form values, process values, enum options, and field options in the database.
//!
//! # Modules
//! - `DatasetImporter`: Handles dataset import logic.
//! - `Patient`: Handles patient-related database operations.
//! - `ProcessDataset`: Handles processing of datasets.
//! - `ProcessTemplatesLoader`: Loads process templates.
//!
//! # Functions
//!
//! ## `CreateFormValueTuples`
//! Converts a `DbState<FormValueIdResultData>` into a tuple containing form value ID, creator, and timestamps.
//!
//! ## `FetchFormValueId`
//! Extracts the form value ID from a tuple returned by `CreateFormValueTuples`.
//!
//! ## `FetchFormValueData`
//! Fetches or creates process and form value IDs as needed, updating or inserting records in the database as appropriate. Handles transaction logic for process and form values, including step management and timestamping.
//!
//! ## `InsertFormFormValues`
//! Inserts child form values for a given field, handling field options and ensuring correct relationships between parent and child form values.
//!
//! ## `ImportEnumOptions`
//! Imports enum options for a field, inserting new options if they do not exist and updating their active status as needed.
//!
//! ## `ImportFieldOptions`
//! Imports field options for a field, inserting new options if they do not exist and updating their active status as needed.
//!
//! # Dependencies
//! - Uses `chrono` for date and time handling.
//! - Uses `welds` for database state and client management.
//! - Relies on custom modules for data access, entities, and infrastructure.
//!
//! # Errors
//! Functions return `anyhow::Result` with `WeldsError` for error handling, particularly for database operation failures.
pub(crate) mod DatasetImporter;
pub(crate) mod Patient;
pub(crate) mod ProcessDataset;
pub(crate) mod ProcessTemplatesLoader;

use crate::{
    DataAccess::SqlScripts::{GetQueryExpression, GetWriteExpression},
    InternalData::Scheme::{
        EnumOptionsResultData, FieldOptionsByFieldIdResultData, FormIdByFormValueIdResultData,
        FormValueIdResultData, ProcessValueIdByPatientIdAndProcessIdResultData,
    },
};
use chrono::{NaiveDateTime, Timelike};
use welds::{state::DbState, Client, WeldsError};
use Common::Database::MsSqlWorker::{executeAsync, fetchDataAsync};
use Entities::Data::FieldCore::{EnumOption, FieldOption};
use Infrastructure::Datasource::{QueryType, WriteToDBType};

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
    let mut formValueIdResults = fetchDataAsync::<FormValueIdResultData>(
        &expression,
        &[patientId, processValueId, formId],
        transaction,
    )
    .await?;

    if formValueIdResults.is_empty() {
        let transactionResult = executeAsync(
            insertFormvaluesExpression,
            &[processValueId, formId, patientId, userId],
            transaction,
        )
        .await?;
        *affectedRows += transactionResult.rows_affected();

        formValueIdResults = fetchDataAsync::<FormValueIdResultData>(
            &expression,
            &[patientId, processValueId, formId],
            transaction,
        )
        .await?;
    }

    let mut formValueResult = None;
    if !formValueIdResults.is_empty() {
        formValueResult = Some(formValueIdResults.first().unwrap());
    }

    if let Some(formValue) = formValueResult.as_ref() {
        let resultData = formValue;
        Ok(CreateFormValueTuples(resultData))
    } else {
        Err(WeldsError::InsertFailed(
            "- Form value ID not found after insertion".to_string(),
        ))
    }
}

pub(crate) async fn _InsertFormValuesById(
    patientId: &String,
    processValueId: &String,
    formId: &String,
    formValueId: &String,
    userId: &String,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;

    let expression =
        GetQueryExpression(&QueryType::QueryFormValueIdResultData.to_string()).unwrap();
    let formValueIdResults = fetchDataAsync::<FormValueIdResultData>(
        &expression,
        &[patientId, processValueId, formId],
        transaction,
    )
    .await?;

    let ref foundFormValueId = match formValueIdResults
        .iter()
        .find(|f| f.id.eq(&formValueId.to_lowercase()))
    {
        Some(f) => f.id.clone(),
        None => formValueId.clone(),
    };

    let insertFormValuesById =
        GetWriteExpression(&WriteToDBType::InsertFormValuesById.to_string()).unwrap();

    let transactionResult = executeAsync(
        &insertFormValuesById,
        &[foundFormValueId, processValueId, formId, patientId, userId],
        transaction,
    )
    .await?;
    affectedRows += transactionResult.rows_affected();

    Ok(affectedRows)
}

pub(crate) async fn InsertFormFormValues(
    patientId: &String,
    processValueId: &String,
    formId: &String,
    parentFormId: Option<&String>,
    fieldId: &String,
    formValueId: &String,
    childFormValueId: &String,
    userId: &String,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;

    if let Some(parent_form_id) = parentFormId {
        let insertFormValuesByIdExpression =
            GetWriteExpression(&WriteToDBType::InsertFormValuesById.to_string()).unwrap();
        let transactionResult = executeAsync(
            &insertFormValuesByIdExpression,
            &[
                formValueId,
                processValueId,
                parent_form_id,
                patientId,
                userId,
            ],
            transaction,
        )
        .await?;
        affectedRows += transactionResult.rows_affected();

        let expression =
            GetQueryExpression(&QueryType::QueryFormIdByFormValueIdResultData.to_string()).unwrap();
        let formIdResultData = fetchDataAsync::<FormIdByFormValueIdResultData>(
            &expression,
            &[formValueId],
            transaction,
        )
        .await?;
        let parentFormId = formIdResultData
            .iter()
            .find(|f| f.formId.eq(parent_form_id))
            .unwrap()
            .formId
            .clone();

        let childFormId = formId.clone();

        let insertFormFormValuesExpression =
            GetWriteExpression(&WriteToDBType::InsertFormFormValues.to_string()).unwrap();

        let transactionResult = executeAsync(
            &insertFormFormValuesExpression,
            &[
                formValueId,
                &parentFormId,
                childFormValueId,
                &childFormId,
                processValueId,
                patientId,
                fieldId,
                userId,
            ],
            transaction,
        )
        .await?;
        affectedRows += transactionResult.rows_affected();
    }

    Ok(affectedRows)
}

pub(crate) async fn ImportEnumOptions(
    insertEnumOptionExpression: &str,
    fieldId: &String,
    formId: &String,
    userId: &String,
    enumOptions: Option<&mut Vec<EnumOption>>,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    match enumOptions {
        Some(enums) => {
            let expression =
                GetQueryExpression(&QueryType::QueryEnumOptionsResultData.to_string()).unwrap();
            let optionResult = fetchDataAsync::<EnumOptionsResultData>(
                &expression,
                &[&false, fieldId, formId],
                transaction,
            )
            .await?;

            for enumOption in enums.into_iter() {
                let enumOptionId;
                let foundEnumOptionId = optionResult
                    .iter()
                    .find(|s| s.id.eq(enumOption.id.as_ref().unwrap_or(&String::new())));
                if foundEnumOptionId.is_none() {
                    if enumOption.id.is_none() {
                        enumOptionId = uuid::Uuid::new_v4().to_string();
                    } else {
                        enumOptionId = enumOption.id.as_ref().unwrap().clone();
                    }
                } else {
                    enumOptionId = foundEnumOptionId.unwrap().id.clone();
                }

                let active = match enumOption.active {
                    Some(a) => a,
                    None => {
                        enumOption.active = Some(true);
                        true
                    }
                };

                let transactionResult = executeAsync(
                    insertEnumOptionExpression,
                    &[
                        &enumOptionId,
                        fieldId,
                        &enumOption.option,
                        enumOption.position.as_ref().unwrap(),
                        &active,
                        userId,
                    ],
                    transaction,
                )
                .await?;
                affectedRows += transactionResult.rows_affected();
            }
        }
        _ => (),
    }

    Ok(affectedRows)
}

pub(crate) async fn ImportFieldOptions(
    insertFieldOptionExpression: &str,
    fieldId: &String,
    formId: &String,
    userId: &String,
    fieldOptions: Option<&mut Vec<FieldOption>>,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut affectedRows = 0;
    match fieldOptions {
        Some(fields) => {
            let expression =
                GetQueryExpression(&QueryType::QueryFieldOptionsByFieldIdResultData.to_string())
                    .unwrap(); // GKO - TODO: Create separate query and result data for field options
            let optionResult = fetchDataAsync::<FieldOptionsByFieldIdResultData>(
                &expression,
                &[&false, fieldId, formId],
                transaction,
            )
            .await?;

            for fieldOption in fields.into_iter() {
                let fieldOptionId;
                let foundFieldOptionId = optionResult
                    .iter()
                    .find(|s| s.id.eq(fieldOption.id.as_ref().unwrap_or(&String::new())));
                if foundFieldOptionId.is_none() {
                    if fieldOption.id.is_none() {
                        fieldOptionId = uuid::Uuid::new_v4().to_string();
                    } else {
                        fieldOptionId = fieldOption.id.as_ref().unwrap().clone();
                    }
                } else {
                    fieldOptionId = foundFieldOptionId.unwrap().id.clone();
                }

                let active = match fieldOption.active {
                    Some(a) => a,
                    None => {
                        fieldOption.active = Some(true);
                        true
                    }
                };

                let transactionResult = executeAsync(
                    insertFieldOptionExpression,
                    &[
                        &fieldOptionId,
                        fieldId,
                        &fieldOption.option,
                        &active,
                        userId,
                    ],
                    transaction,
                )
                .await?;
                affectedRows += transactionResult.rows_affected();
            }
        }
        _ => (),
    }

    Ok(affectedRows)
}
