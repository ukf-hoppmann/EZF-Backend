use crate::{
    DataAccess::SqlScripts::{ GetQueryExpression, GetWriteExpression },
    InternalData::users::DBUser,
    Transformation::Write::DBImport::{
        Patient::ImportPatient,
        ProcessDataset::import_process_dataset,
    },
};
use base64::{ engine::general_purpose, Engine };
use Common::Database::MsSqlWorker::fetchDataAsync;
use Infrastructure::Datasource::{ QueryType, WriteToDBType };
use welds::{ Client, WeldsError };

#[derive(Default)]
struct DatasetImportSqlScripts {
    insert_patient: String,
    update_patient: String,
    insert_patient_identifier: String,
    update_patient_identifier: String,

    insert_form: String,
    insert_field: String,
    insert_process: String,
    insert_enum_option: String,
    insert_field_option: String,
    insert_form_field: String,
    insert_process_forms: String,
    insert_form_form_fields: String,
    update_form_form_fields: String,

    insert_process_values: String,
    update_process_values: String,
    insert_form_values: String,
    update_form_values: String,
    insert_form_form_values: String,
    update_form_form_values: String,
}

impl DatasetImportSqlScripts {
    fn from_script_names(script_names: &[&str]) -> Result<Self, WeldsError> {
        let mut scripts = Self::default();

        for script_name in script_names {
            let Ok(write_type) = script_name.parse::<WriteToDBType>() else {
                continue;
            };

            let sql = GetWriteExpression(script_name).ok_or_else(|| {
                WeldsError::InsertFailed(format!("SQL script '{}' not found", script_name))
            })?;

            match write_type {
                WriteToDBType::InsertPatient => {
                    scripts.insert_patient = sql;
                }
                WriteToDBType::UpdatePatient => {
                    scripts.update_patient = sql;
                }
                WriteToDBType::InsertPatientIdentifier => {
                    scripts.insert_patient_identifier = sql;
                }
                WriteToDBType::UpdatePatientIdentifier => {
                    scripts.update_patient_identifier = sql;
                }
                WriteToDBType::InsertForm => {
                    scripts.insert_form = sql;
                }
                WriteToDBType::InsertProcess => {
                    scripts.insert_process = sql;
                }
                WriteToDBType::InsertField => {
                    scripts.insert_field = sql;
                }
                WriteToDBType::InsertEnumOption => {
                    scripts.insert_enum_option = sql;
                }
                WriteToDBType::InsertFieldOption => {
                    scripts.insert_field_option = sql;
                }
                WriteToDBType::InsertFormField => {
                    scripts.insert_form_field = sql;
                }
                WriteToDBType::InsertProcessForms => {
                    scripts.insert_process_forms = sql;
                }
                WriteToDBType::InsertFormFormFields => {
                    scripts.insert_form_form_fields = sql;
                }
                WriteToDBType::UpdateFormFormFields => {
                    scripts.update_form_form_fields = sql;
                }
                WriteToDBType::InsertProcessValues => {
                    scripts.insert_process_values = sql;
                }
                WriteToDBType::UpdateProcessValues => {
                    scripts.update_process_values = sql;
                }
                WriteToDBType::InsertFormValues => {
                    scripts.insert_form_values = sql;
                }
                WriteToDBType::UpdateFormValues => {
                    scripts.update_form_values = sql;
                }
                WriteToDBType::InsertFormFormValues => {
                    scripts.insert_form_form_values = sql;
                }
                WriteToDBType::UpdateFormFormValues => {
                    scripts.update_form_form_values = sql;
                }
                unsupported => {
                    return Err(
                        WeldsError::InsertFailed(
                            format!("Unsupported write operation: {:?}", unsupported)
                        )
                    );
                }
            }
        }

        Ok(scripts)
    }
}

pub(crate) async fn dataset_import(
    username: &str,
    expressions: &[String],
    transaction: &dyn Client
) -> Result<u64, WeldsError> {
    let user_expression = GetQueryExpression(&QueryType::QueryUserByName.to_string()).ok_or_else(
        || { WeldsError::InsertFailed("SQL script for user lookup not found".to_string()) }
    )?;

    let users = fetchDataAsync::<DBUser>(
        &user_expression,
        &[&username.to_string()],
        transaction
    ).await?;

    let user = users
        .first()
        .ok_or_else(|| { WeldsError::InsertFailed(format!("User '{}' not found", username)) })?;

    let user_id = user.id.clone();

    let first_expression = expressions
        .first()
        .ok_or_else(|| {
            WeldsError::InsertFailed("No dataset import expression provided".to_string())
        })?;

    let (encoded_json, script_list) = first_expression
        .split_once(':')
        .ok_or_else(|| {
            WeldsError::InsertFailed(
                "Invalid dataset import expression. Expected '<base64-json>:<script-list>'".to_string()
            )
        })?;

    let script_names: Vec<&str> = script_list
        .split(':')
        .map(str::trim)
        .filter(|script| !script.is_empty())
        .collect();

    let scripts = DatasetImportSqlScripts::from_script_names(&script_names)?;

    let decoded_json = general_purpose::STANDARD
        .decode(encoded_json.trim())
        .map_err(|err| {
            WeldsError::InsertFailed(format!("Failed to decode base64 JSON: {}", err))
        })?;

    let json = String::from_utf8(decoded_json).map_err(|err| {
        WeldsError::InsertFailed(format!("Decoded JSON is not valid UTF-8: {}", err))
    })?;

    let mut affected_rows = 0;
    let loading = true;

    let patient_id = ImportPatient(
        &json,
        &user_id,
        &scripts.insert_patient,
        &scripts.update_patient,
        &scripts.insert_patient_identifier,
        &scripts.update_patient_identifier,
        &mut affected_rows,
        transaction
    ).await?;

    import_process_dataset(
        &json,
        loading,
        &patient_id,
        &user_id,
        &scripts.insert_process,
        &scripts.insert_form,
        &scripts.insert_process_forms,
        &scripts.insert_field,
        &scripts.insert_enum_option,
        &scripts.insert_field_option,
        &scripts.insert_form_field,
        &scripts.insert_form_form_fields,
        &scripts.update_form_form_fields,
        &scripts.insert_form_values,
        &scripts.insert_process_values,
        &scripts.update_process_values,
        &mut affected_rows,
        transaction
    ).await?;

    Ok(affected_rows)
}

#[allow(non_snake_case)]
pub(crate) async fn DatasetImport(
    username: &str,
    expressions: &Vec<String>,
    transaction: &dyn Client
) -> Result<u64, WeldsError> {
    dataset_import(username, expressions.as_slice(), transaction).await
}
