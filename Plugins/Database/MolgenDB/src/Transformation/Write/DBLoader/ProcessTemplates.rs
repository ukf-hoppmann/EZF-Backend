//! This module provides functionality for processing and loading templates into the database.
//!
//! It utilizes SQL scripts for querying and writing expressions, and interacts with internal data
//! structures such as users, field types, and scheme-related identifiers (fields, forms, processes).
//!
//! # Modules Used
//! - `DataAccess::SqlScripts`: For obtaining SQL query and write expressions.
//! - `InternalData::users::DBUser`: Represents a database user.
//! - `InternalData::KindOfFieldType`: Enum for different field types.
//! - `InternalData::Scheme`: Contains result data types for field, form, and process identifiers.
//!
//! # Purpose
//! The main purpose of this module is to facilitate the transformation and writing of process templates
//! into the database, ensuring correct mapping and identification of fields, forms, and processes.
use crate::{
    DataAccess::SqlScripts::{GetQueryExpression, GetWriteExpression},
    InternalData::{
        users::DBUser,
        KindOfFieldType,
        Scheme::{
            FieldIdByFieldNameResultData, FormIdByFormNameResultData,
            ProcessIdByProcessNameResultData,
        },
    },
};
use base64::{engine::general_purpose, Engine};
use serde_derive::Deserialize;
use serde_derive::Serialize;
use welds::{Client, WeldsError};
use Common::Database::MsSql::ConnectionFactory::{executeAsync, fetchData, fetchDataAsync};
use Infrastructure::Datasource::{QueryType, WriteToDBType};

type Root = Vec<Proccess>;
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Proccess {
    #[serde(rename = "process_id")]
    pub process_id: String,
    #[serde(rename = "process_name")]
    pub process_name: String,
    #[serde(rename = "created_at")]
    pub created_at: String,
    pub forms: Vec<Form>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Form {
    #[serde(rename = "form_id")]
    pub form_id: String,
    #[serde(rename = "form_name")]
    pub form_name: String,
    #[serde(rename = "form_position")]
    pub form_position: i32,
    #[serde(rename = "form_fields")]
    pub form_fields: Vec<FormField>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FormField {
    #[serde(rename = "field_id")]
    pub field_id: String,
    #[serde(rename = "field_name")]
    pub field_name: String,
    #[serde(rename = "field_abbreviation")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_abbreviation: Option<String>,
    #[serde(rename = "field_type")]
    pub field_type: String,
    #[serde(rename = "field_mandatory")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_mandatory: Option<bool>,
    #[serde(rename = "field_value")]
    pub field_value: String,
    #[serde(rename = "enum_values")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enum_values: Option<Vec<String>>,
}

async fn InsertProcesses(
    processes: &mut Vec<Proccess>,
    userId: &String,
    affectedRows: &mut u64,
    insertProcessExpression: &str,
    insertFormExpression: &str,
    insertProcessFormsExpression: &str,
    insertFieldExpression: &str,
    insertEnumOptionExpression: &str,
    insertFormFieldExpression: &str,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    for process in processes.iter_mut() {
        let processName = &process.process_name;
        let transactionResult =
            executeAsync(insertProcessExpression, &[processName, userId], transaction).await?;
        *affectedRows += transactionResult.rows_affected();

        let expression =
            GetQueryExpression(&QueryType::QueryProcessIdByProcessNameResultData.to_string())
                .unwrap();
        let processes = fetchDataAsync::<ProcessIdByProcessNameResultData>(
            &expression,
            &[processName, userId],
            transaction,
        )
        .await?;
        process.process_id = processes.first().unwrap().id.clone();
        InsertForms(
            process,
            userId,
            affectedRows,
            insertFormExpression,
            insertProcessFormsExpression,
            insertFieldExpression,
            insertEnumOptionExpression,
            insertFormFieldExpression,
            transaction,
        )
        .await?;
    }
    Ok(*affectedRows)
}

async fn InsertForms(
    process: &mut Proccess,
    userId: &String,
    affectedRows: &mut u64,
    insertFormExpression: &str,
    insertProcessFormsExpression: &str,
    insertFieldExpression: &str,
    insertEnumOptionExpression: &str,
    insertFormFieldExpression: &str,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    for form in process.forms.iter_mut() {
        let formName = form.form_name.clone();
        let formPosition = form.form_position - 1;
        let transactionResult =
            executeAsync(insertFormExpression, &[&formName, userId], transaction).await?;
        *affectedRows += transactionResult.rows_affected();
        let expression =
            GetQueryExpression(&QueryType::QueryFormIdByFormNameResultData.to_string()).unwrap();
        let forms = fetchDataAsync::<FormIdByFormNameResultData>(
            &expression,
            &[&formName, userId],
            transaction,
        )
        .await?;
        form.form_id = forms.first().unwrap().id.clone();
        let transactionResult = executeAsync(
            insertProcessFormsExpression,
            &[&process.process_id, &form.form_id, &formPosition, userId],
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
    }

    Ok(*affectedRows)
}

async fn InsertFields(
    form: &Form,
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
    for field in form.form_fields.iter() {
        let fieldName = field.field_name.clone();
        let mut fieldType = field.field_type.clone();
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
        let fieldEnumTypeResult = fieldType.to_uppercase().parse::<KindOfFieldType>();
        if let Ok(fieldEnumType) = fieldEnumTypeResult {
            match fieldEnumType {
                KindOfFieldType::BOOLEAN => {
                    fieldType = KindOfFieldType::BOOL.to_string().to_lowercase();
                }
                _ => {}
            }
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
            &[&fieldName, &fieldType, userId],
            transaction,
        )
        .await?;
        let fieldId = fields.first().unwrap().id.clone();
        let fieldEnumTypeResult = fieldType.to_uppercase().parse::<KindOfFieldType>();
        if let Ok(fieldEnumType) = fieldEnumTypeResult {
            match fieldEnumType {
                KindOfFieldType::ENUM => {
                    if let Some(enums) = enumValues.as_ref() {
                        let mut enumPosition = 0;
                        for enumOption in enums.iter() {
                            let transactionResult = executeAsync(
                                insertEnumOptionExpression,
                                &[&fieldId, enumOption, &enumPosition, userId],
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
                &fieldId,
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

pub(crate) async fn InsertLoaderData(
    expressions: &Vec<String>,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let userExpression = GetQueryExpression(&QueryType::QueryUser.to_string()).unwrap();
    let user = fetchData::<DBUser>(
        &userExpression,
        &[&crate::CURRENT_USERNAME.to_string()],
        transaction,
    )?;

    let ref mut affectedRows = 0;
    let ref mut insertFormExpression = String::default();
    let ref mut insertFieldExpression = String::default();
    let ref mut insertProcessExpression = String::default();
    let ref mut insertEnumOptionExpression = String::default();
    let ref mut insertFormFieldExpression = String::default();
    let ref mut insertProcessFormsExpression = String::default();

    let ref userId = user.first().unwrap().id;
    let firstOption = expressions[0].split_once(':');
    let first = firstOption.as_ref().unwrap();
    let sqlScripts: Vec<_> = first.1.split(':').collect();

    for expression in sqlScripts.iter() {
        let expressionEnum = expression.parse::<WriteToDBType>();
        if let Ok(expr) = expressionEnum {
            match expr {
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
                _ => unimplemented!(),
            }
        }
    }

    let param = first.0.trim().to_string();
    let encodedJson = general_purpose::STANDARD.decode(&param);
    if let Ok(decodedJson) = encodedJson {
        let json = String::from_utf8(decodedJson).unwrap();
        let mut rootResult = serde_json::from_str::<Root>(&json);
        if let Ok(processes) = rootResult.as_mut() {
            InsertProcesses(
                processes,
                userId,
                affectedRows,
                insertProcessExpression,
                insertFormExpression,
                insertProcessFormsExpression,
                insertFieldExpression,
                insertEnumOptionExpression,
                insertFormFieldExpression,
                transaction,
            )
            .await?;
        }
    }

    Ok(*affectedRows)
}
