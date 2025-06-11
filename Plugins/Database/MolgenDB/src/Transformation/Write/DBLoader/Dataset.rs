/// This module provides functionality for loading datasets into the database.
///
/// It imports necessary modules and types for:
/// - Accessing SQL scripts for query and write expressions.
/// - Handling internal data structures such as users, field types, and scheme-related results.
/// - Performing transformations and updates for forms and patients.
///
/// The imported items are used to facilitate the process of transforming and writing data
/// into the database in a structured and type-safe manner.
use crate::{
    DataAccess::SqlScripts::{GetQueryExpression, GetWriteExpression},
    InternalData::{
        users::DBUser,
        KindOfFieldType,
        Scheme::{
            FieldIdByFieldNameResultData, PatientResultData, ProcessIdByProcessNameResultData,
            ProcessValueIdByPatientIdAndProcessIdResultData,
        },
    },
    Transformation::Write::{FormUpdater::SaveForm, PatientUpdater::SavePatient},
};
use base64::{engine::general_purpose, Engine};
use serde_derive::Deserialize;
use serde_derive::Serialize;
use welds::{Client, WeldsError};
use Common::Database::MsSql::ConnectionFactory::{executeAsync, fetchData, fetchDataAsync};
use Entities::Data::{FormData::Form, PatientCore::PatientCore, ProcessCore::Process};
use Infrastructure::Datasource::{QueryType, WriteToDBType};

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
struct Patient {
    pub dataassoc: PatientCore,
}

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

pub(crate) async fn InsertLoaderDataset(
    username: &str,
    expressions: &Vec<String>,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let userExpression = GetQueryExpression(&QueryType::QueryUser.to_string()).unwrap();
    let user = fetchData::<DBUser>(&userExpression, &[&username.to_string()], transaction)?;

    let ref mut affectedRows = 0;
    let ref mut insertPatientExpression = String::default();
    let ref mut updatePatientExpression = String::default();
    let ref mut insertPatientIdentifierExpression = String::default();
    let ref mut updatePatientIdentifierExpression = String::default();
    let ref mut insertFormExpression = String::default();
    let ref mut insertFieldExpression = String::default();
    let ref mut insertProcessExpression = String::default();
    let ref mut insertEnumOptionExpression = String::default();
    let ref mut insertFormFieldExpression = String::default();
    let ref mut insertProcessFormsExpression = String::default();
    let ref mut formvaluesExpression = String::default();
    let ref mut insertprocessvaluesExpression = String::default();
    let ref mut updateprocessvaluesExpression = String::default();

    let ref userId = user.first().unwrap().id;
    let firstOption = expressions[0].split_once(':');
    let first = firstOption.as_ref().unwrap();
    let sqlScripts: Vec<_> = first.1.split(':').collect();

    for expression in sqlScripts.iter() {
        let expressionEnum = expression.parse::<WriteToDBType>();
        if let Ok(expr) = expressionEnum {
            match expr {
                WriteToDBType::InsertPatient => {
                    *insertPatientExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::UpdatePatient => {
                    *updatePatientExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertPatientIdentifier => {
                    *insertPatientIdentifierExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::UpdatePatientIdentifier => {
                    *updatePatientIdentifierExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertForm => {
                    *insertFormExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertProcess => {
                    *insertProcessExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertField => {
                    *insertFieldExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertEnumOption => {
                    *insertEnumOptionExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertFormField => {
                    *insertFormFieldExpression = GetWriteExpression(expression).unwrap();
                }
                WriteToDBType::InsertProcessForms => {
                    *insertProcessFormsExpression = GetWriteExpression(expression).unwrap();
                }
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

    let param = first.0.trim().to_string();
    let encodedJson = general_purpose::STANDARD.decode(&param);
    if let Ok(decodedJson) = encodedJson {
        let json = String::from_utf8(decodedJson).unwrap();
        let mut patientResult = serde_json::from_str::<Patient>(&json);
        if let Ok(patientRef) = patientResult.as_mut() {
            let ref mut patient = patientRef.dataassoc;

            let expression =
                GetQueryExpression(&QueryType::QueryPatientResultData.to_string()).unwrap();
            let patients = fetchDataAsync::<PatientResultData>(
                &expression,
                &[&patient.primary_hospital_id],
                transaction,
            )
            .await?;

            let isNew = patients.is_empty();
            if isNew {
                patient.id = Some(uuid::Uuid::new_v4().to_string());
            } else {
                patient.id = Some(patients.first().unwrap().id.clone());
            }

            SavePatient(
                isNew,
                patient,
                userId,
                insertPatientExpression,
                updatePatientExpression,
                insertPatientIdentifierExpression,
                updatePatientIdentifierExpression,
                affectedRows,
                transaction,
            )
            .await?;

            let mut datasetResult = serde_json::from_str::<Dataset>(&json);
            if let Ok(dataset) = datasetResult.as_mut() {
                let ref mut process = dataset.process;
                let patientId = patient.id.as_mut().unwrap();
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
            } else if let Err(e) = datasetResult {
                return Err(WeldsError::InsertFailed(format!(
                    "Failed to parse dataset: {}",
                    e
                )));
            }
        } else if let Err(e) = patientResult {
            return Err(WeldsError::InsertFailed(format!(
                "Failed to parse patient: {}",
                e
            )));
        }
    }

    Ok(*affectedRows)
}
