//! This module provides functions for importing and inserting process datasets into the database,
//! including processes, forms, fields, and their associated values. The main entry point is
//! `ImportProcessDataset`, which takes a JSON representation of a dataset and persists it to the
//! database using a set of provided SQL expressions and a transaction client.
//!
//! # Main Functions
//!
//! - `ImportProcessDataset`: Parses a JSON string into a `Dataset` and inserts its contents into the database.
//! - `InsertDataset`: Handles the insertion or update of a process and its associated forms.
//! - `InsertOrUpdateProcess`: Inserts a new process or updates an existing one based on process name and ID.
//! - `InsertForms`: Inserts forms associated with a process, including their fields and values.
//! - `InsertFields`: Inserts fields for a form, including enum and field options, and handles child forms.
//! - `InsertChildForms`: Recursively inserts child forms for fields of type `FORM`.
//! - `InsertValues`: Inserts or updates values for each field in a form, supporting various field types.
//!
//! # Error Handling
//!
//! Functions return `anyhow::Result` with `WeldsError` for error propagation. Errors are logged using
//! the application's logging infrastructure when field values cannot be set.
//!
//! # Parameters
//!
//! Most functions require:
//! - SQL expression strings for various insert operations
//! - A mutable reference to the affected rows counter
//! - A transaction client implementing the `Client` trait
//! - User and patient identifiers
//! - Data structures representing processes, forms, and fields
//!
//! # Field Types Supported
//!
//! - `ENUM`, `STR`, `DATE`, `DATETIME`, `BOOL`, `INTEGER`, `FLOAT`, `FORM`
//!
//! # Usage
//!
//! Call `ImportProcessDataset` with the appropriate parameters to import a process dataset from JSON.
//! The function will handle all necessary insertions and updates, including nested forms and field values.
//!
//! # Dependencies
//!
//! - `serde` for JSON deserialization
//! - `uuid` for generating unique identifiers
//! - `welds` for database client and error handling
//! - Application-specific modules for SQL scripts, entities, and logging
use crate::Transformation::Write::DBImport::InsertFormFormValues;
use crate::Transformation::Write::Entities::FieldOptionValue::{
    InvalidateFieldOptionValue, SetFieldOptionValue,
};
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    InternalData::{
        KindOfFieldType,
        Scheme::{
            FieldIdByFieldNameResultData, FormIdByFormNameResultData,
            ProcessIdByProcessNameResultData, ProcessformByIdResultData,
        },
    },
    Transformation::Write::{
        DBImport::{ImportEnumOptions, ImportFieldOptions},
        Entities::{
            BooleanValue::{InvalidateBooleanValue, SetBoolValue},
            DatetimeValue::{InvalidateDatetimeValue, SetDateValue, SetDatetimeValue},
            EnumValue::{InvalidateEnumValue, SetEnumValue},
            NumberValue::{InvalidateNumberValue, SetFloatValue, SetIntValue},
            TextValue::{InvalidateTextValue, SetTextValue},
        },
    },
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use welds::{Client, WeldsError};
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
    loading: bool,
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
        loading,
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
        insertProcessValuesExpression,
        updateProcessValuesExpression,
        transaction,
    )
    .await?;

    Ok(*affectedRows)
}

async fn InsertChildForms(
    loading: bool,
    forms: &mut Vec<Form>,
    parentFormId: Option<&String>,
    pivotFieldId: &String,
    userId: &String,
    affectedRows: &mut u64,
    patientId: &mut String,
    processValueId: &String,
    formValueId: &String,
    insertFormExpression: &str,
    insertFieldExpression: &str,
    insertEnumOptionExpression: &str,
    insertFieldOptionExpression: &str,
    insertFormFieldExpression: &str,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut hasErrors = false;

    for form in forms.into_iter() {
        let ref formName = form.form_name;
        if form.form_label.is_none() {
            form.form_label = Some(formName.clone());
        }

        let active = match form.active {
            Some(a) => a,
            None => {
                form.active = Some(true);
                form.active.unwrap()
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

        // Extract form_id before mutable borrow
        let formId = form.form_id.as_ref().unwrap().clone();

        let transactionResult = executeAsync(
            insertFormExpression,
            &[
                &formId,
                formName,
                form.form_label.as_ref().unwrap(),
                &active,
                userId,
            ],
            transaction,
        )
        .await?;
        *affectedRows += transactionResult.rows_affected();

        let pivotFieldId = Some(pivotFieldId);

        InsertFields(
            loading,
            form,
            userId,
            affectedRows,
            patientId,
            processValueId,
            formValueId,
            insertFormExpression,
            insertFieldExpression,
            insertEnumOptionExpression,
            insertFieldOptionExpression,
            insertFormFieldExpression,
            transaction,
        )
        .await?;

        let formValueId = match form.parent_form_value_id.as_ref() {
            Some(id) => id,
            None => formValueId,
        };

        let childFormValueId = form.child_form_value_id.as_ref();

        InsertValues(
            loading, // Indicates if value inserting based on loader
            &mut hasErrors,
            form,
            parentFormId,
            pivotFieldId,
            userId,
            patientId,
            processValueId,
            formValueId,
            childFormValueId, // parentFormValueId is None for root forms
            affectedRows,
            transaction,
        )
        .await?;

        if hasErrors {
            return Err(WeldsError::InsertFailed(
                "- One or more field values could not be set due loading data".to_string(),
            ));
        }
    }

    Ok(*affectedRows)
}

async fn InsertForms(
    loading: bool,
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
    insertProcessValuesExpression: &str,
    updateProcessValuesExpression: &str,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let new = false;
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
                form.active.unwrap()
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

        let formId = form.form_id.as_ref().unwrap().clone();
        let formPosition = form.form_position;

        let transactionResult = executeAsync(
            insertFormExpression,
            &[
                &formId,
                formName,
                form.form_label.as_ref().unwrap(),
                &active,
                userId,
            ],
            transaction,
        )
        .await?;
        *affectedRows += transactionResult.rows_affected();

        let ref formValueData = super::FetchFormValueData(
            new,
            loading,
            affectedRows,
            &formId,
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

        let ref formValueId = super::FetchFormValueId(formValueData);

        let processformexpression =
            GetQueryExpression(&QueryType::QueryProcessFormByIdResultData.to_string()).unwrap();
        let processform = fetchDataAsync::<ProcessformByIdResultData>(
            &processformexpression,
            &[processId, &formId, &formPosition],
            transaction,
        )
        .await?;

        if processform.is_empty() {
            let transactionResult = executeAsync(
                insertProcessFormsExpression,
                &[processId, &formId, &formPosition, &active, userId],
                transaction,
            )
            .await?;
            *affectedRows += transactionResult.rows_affected();
        }

        let pivotFieldId = None;

        InsertFields(
            loading,
            form,
            userId,
            affectedRows,
            patientId,
            processValueId,
            formValueId,
            insertFormExpression,
            insertFieldExpression,
            insertEnumOptionExpression,
            insertFieldOptionExpression,
            insertFormFieldExpression,
            transaction,
        )
        .await?;

        let parentFormId = Some(formId);
        let childFormValueId = form.child_form_value_id.clone();

        InsertValues(
            loading, // Indicates if value inserting based on loader
            &mut hasErrors,
            form,
            parentFormId.as_ref(),
            pivotFieldId,
            userId,
            patientId,
            processValueId,
            formValueId,
            childFormValueId.as_ref(), // parentFormValueId is None for root forms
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

pub(crate) async fn InsertFields(
    loading: bool,
    form: &mut Form,
    userId: &String,
    affectedRows: &mut u64,
    patientId: &mut String,
    processValueId: &String,
    formValueId: &String,
    insertFormExpression: &str,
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

                    if field.child_forms.is_some() {
                        let ref pivotFieldId = fieldId.clone();
                        let parentFormId = Some(formId);
                        let forms = field.child_forms.as_mut().unwrap();
                        Box::pin(InsertChildForms(
                            loading,
                            forms,
                            parentFormId,
                            pivotFieldId,
                            userId,
                            affectedRows,
                            patientId,
                            processValueId,
                            formValueId,
                            insertFormExpression,
                            insertFieldExpression,
                            insertEnumOptionExpression,
                            insertFieldOptionExpression,
                            insertFormFieldExpression,
                            transaction,
                        ))
                        .await?;
                    }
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

pub(crate) async fn InsertValues(
    loading: bool,
    hasErrors: &mut bool,
    form: &Form,
    parentFormId: Option<&String>,
    pivotFieldId: Option<&String>,
    userId: &String,
    patientId: &mut String,
    processValueId: &String,
    formValueId: &String,
    childFormValueId: Option<&String>,
    affectedRows: &mut u64,
    transaction: &dyn Client,
) -> anyhow::Result<(), WeldsError> {
    // get the form value id of the form values mapping table
    let formId = match form.form_id.as_ref() {
        Some(id) => id,
        None => {
            return Err(WeldsError::InsertFailed(format!(
                "- Form ID is missing for form '{}'",
                form.form_name
            )))
        }
    };

    if childFormValueId.is_some() {
        let fieldId = match pivotFieldId {
            Some(id) => id,
            None => {
                return Err(WeldsError::InsertFailed(format!(
                    "- Pivot field ID is missing for form '{}'",
                    form.form_name
                )))
            }
        };
        *affectedRows += InsertFormFormValues(
            patientId,
            processValueId,
            formId,
            parentFormId,
            fieldId,
            formValueId,
            childFormValueId.unwrap(),
            userId,
            transaction,
        )
        .await?;
    }

    if let Some(formFields) = form.form_fields.as_ref() {
        let readFormValueId = match childFormValueId {
            Some(id) => Some(id.clone()),
            _ => Some(formValueId.clone()),
        };

        for field in formFields.iter() {
            let fieldId = field.field_id.as_ref().unwrap();
            let fieldTypeResult = field.field_type.to_uppercase().parse::<KindOfFieldType>();
            if let Ok(fieldType) = fieldTypeResult {
                let mut shouldSetupValue = !loading;

                let mut tmpFormValueId = Some(readFormValueId.as_ref().unwrap().clone());

                match fieldType {
                    KindOfFieldType::ENUM => {
                        if loading {
                            shouldSetupValue =
                            crate::Transformation::Query::Entities::EnumValue::GetEnumValueAsId(
                                fieldId,
                                &patientId,
                                &processValueId,
                                &formId,
                                &mut tmpFormValueId,
                                transaction,
                            )
                            .await?
                            .is_null();
                        }

                        if shouldSetupValue {
                            if !field.field_value.is_null() {
                                *affectedRows += SetEnumValue(
                                    readFormValueId.as_ref().unwrap(),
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
                                &mut tmpFormValueId,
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
                                *affectedRows += InvalidateEnumValue(
                                    readFormValueId.as_ref().unwrap(),
                                    fieldId,
                                    userId,
                                    transaction,
                                )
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
                                    &mut tmpFormValueId,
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
                                    readFormValueId.as_ref().unwrap(),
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
                                    &mut tmpFormValueId,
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
                                *affectedRows += InvalidateTextValue(
                                    readFormValueId.as_ref().unwrap(),
                                    fieldId,
                                    userId,
                                    transaction,
                                )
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
                                &mut tmpFormValueId,
                                transaction,
                            )
                            .await?
                            .is_null();
                        }

                        if shouldSetupValue {
                            if !field.field_value.is_null() {
                                *affectedRows += SetDateValue(
                                    readFormValueId.as_ref().unwrap(),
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
                                &mut tmpFormValueId,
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
                                *affectedRows += InvalidateDatetimeValue(
                                    readFormValueId.as_ref().unwrap(),
                                    fieldId,
                                    userId,
                                    transaction,
                                )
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
                            &mut tmpFormValueId,
                            transaction,
                        )
                        .await?
                        .is_null();
                        }

                        if shouldSetupValue {
                            if !field.field_value.is_null() {
                                *affectedRows += SetDatetimeValue(
                                    readFormValueId.as_ref().unwrap(),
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
                                &mut tmpFormValueId,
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
                                *affectedRows += InvalidateDatetimeValue(
                                    readFormValueId.as_ref().unwrap(),
                                    fieldId,
                                    userId,
                                    transaction,
                                )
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
                                    &mut tmpFormValueId,
                                    transaction,
                                )
                                .await?
                                .is_null();
                        }

                        if shouldSetupValue {
                            if !field.field_value.is_null() {
                                *affectedRows += SetBoolValue(
                                    readFormValueId.as_ref().unwrap(),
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
                                &mut tmpFormValueId,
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
                                *affectedRows += InvalidateBooleanValue(
                                    readFormValueId.as_ref().unwrap(),
                                    fieldId,
                                    userId,
                                    transaction,
                                )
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
                                    &mut tmpFormValueId,
                                    transaction,
                                )
                                .await?
                                .is_null();
                        }

                        if shouldSetupValue {
                            if !field.field_value.is_null() {
                                *affectedRows += SetIntValue(
                                    readFormValueId.as_ref().unwrap(),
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
                                    &mut tmpFormValueId,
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
                                *affectedRows += InvalidateNumberValue(
                                    readFormValueId.as_ref().unwrap(),
                                    fieldId,
                                    userId,
                                    transaction,
                                )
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
                                    &mut tmpFormValueId,
                                    transaction,
                                )
                                .await?
                                .is_null();
                        }

                        if shouldSetupValue {
                            if !field.field_value.is_null() {
                                *affectedRows += SetFloatValue(
                                    readFormValueId.as_ref().unwrap(),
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
                                &mut tmpFormValueId,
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
                                *affectedRows += InvalidateNumberValue(
                                    readFormValueId.as_ref().unwrap(),
                                    fieldId,
                                    userId,
                                    transaction,
                                )
                                .await?;
                            }
                        }
                    }
                    KindOfFieldType::FORM => {
                        if loading {
                            shouldSetupValue =
                                crate::Transformation::Query::Entities::FieldOptionValue::GetFieldOptionAsId(
                                    fieldId,
                                    transaction,
                                )
                                .await?
                                .is_null();
                        }

                        if shouldSetupValue {
                            if !field.field_value.is_null() {
                                *affectedRows += SetFieldOptionValue(
                                    formId,
                                    fieldId,
                                    userId,
                                    &field.field_value,
                                    transaction,
                                )
                                .await?;
                                if crate::Transformation::Query::Entities::FieldOptionValue::GetFieldOptionAsId(
                                    fieldId,
                                    transaction,
                                )
                                .await?
                                .is_null()
                            {
                                *hasErrors = true;
                                let msg = format!(
                                    "Field option {} was not set for field ID: {}",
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
                                *affectedRows += InvalidateFieldOptionValue(
                                    formId,
                                    fieldId,
                                    userId,
                                    transaction,
                                )
                                .await?;
                            }
                        }
                    }
                    _ => unimplemented!(),
                }
            }
        }
    }

    Ok(())
}

pub(crate) async fn ImportProcessDataset(
    json: &str,
    loading: bool,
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
    insertprocessValuesExpression: &str,
    updateprocessValuesExpression: &str,
    affectedRows: &mut u64,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let mut datasetResult = serde_json::from_str::<Dataset>(&json);
    if let Ok(dataset) = datasetResult.as_mut() {
        let ref mut process = dataset.process;
        InsertDataset(
            loading,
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
            insertprocessValuesExpression,
            updateprocessValuesExpression,
            transaction,
        )
        .await?;
    }

    return Ok(*affectedRows);
}
