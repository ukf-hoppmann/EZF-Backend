/// Saves or updates a patient record in the database, including patient identifiers.
///
/// # Arguments
///
/// * `isNew` - Indicates whether the patient is new (`true`) or existing (`false`).
/// * `patient` - A mutable reference to the `PatientCore` struct representing the patient data.
/// * `userId` - The ID of the user performing the operation.
/// * `insertPatientExpression` - SQL expression for inserting a new patient.
/// * `updatePatientExpression` - SQL expression for updating an existing patient.
/// * `insertPatientIdentifierExpression` - SQL expression for inserting a new patient identifier.
/// * `updatePatientIdentifierExpression` - SQL expression for updating an existing patient identifier.
/// * `affectedRows` - A mutable reference to the count of affected rows.
/// * `transaction` - A reference to the database transaction client.
///
/// # Returns
///
/// Returns the total number of affected rows as a `Result<u64, WeldsError>`.
///
/// # Errors
///
/// Returns a `WeldsError` if any database operation fails or if the date format is invalid.
use crate::{
    DataAccess::{
        PatientReader::PatientReader::read_patient_table,
        SqlScripts::{ GetQueryExpression, GetWriteExpression },
    },
    Filtering::CachedFilterManager::CREATED_BY_COLUMN,
    InternalData::{ Scheme::PatientIdentifierListResultData, users::DBUser },
    Transformation::Query::UserGroups::CreateUserGroupIds,
};
use anyhow::anyhow;
use dyn_fmt::AsStrFormatExt;
use std::collections::BTreeSet;
use base64::{ engine::general_purpose, Engine };
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::{ executeAsync, fetchDataAsync };
use Entities::{
    Data::{ PatientCore::{ PatientCore, Sex }, PersistCore::PersistData },
    Repositories::PersistDataRepository::PersistDataRepository,
};
use Infrastructure::Datasource::{ QueryType, WriteToDBType };

pub(crate) async fn SavePatient(
    isNew: bool,
    patient: &mut PatientCore,
    userId: &str,
    insertPatientExpression: &str,
    updatePatientExpression: &str,
    insertPatientIdentifierExpression: &str,
    updatePatientIdentifierExpression: &str,
    affectedRows: &mut u64,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let sex;
    match patient.sex {
        Sex::Male => {
            sex = "m".to_string();
        }
        Sex::Female => {
            sex = "f".to_string();
        }
        Sex::Unknown => {
            sex = "u".to_string();
        }
    }

    let user_id = &userId.to_string();

    let mut date = None;
    if let Some(dateStr) = patient.date_of_birth.as_str() {
        date = match chrono::NaiveDate::parse_from_str(dateStr, "%Y-%m-%d") {
            Ok(date) => Some(date.clone()),
            Err(_) => None,
        };
        if date.is_none() {
            date = match chrono::NaiveDateTime::parse_from_str(dateStr, "%Y-%m-%dT%H:%M:%S%.fZ") {
                Ok(date) => Some(date.date()),
                Err(_) => {
                    return Err(WeldsError::InsertFailed("- Invalid date".to_string()));
                }
            };
        }
    }

    if isNew {
        let transactionResult = executeAsync(
            insertPatientExpression,
            &[
                patient.id.as_ref().unwrap(),
                &patient.first_name,
                &patient.last_name,
                &patient.primary_hospital_id,
                date.as_ref().unwrap(),
                &sex,
                user_id,
            ],
            transaction
        ).await?;
        *affectedRows += transactionResult.rows_affected();
    } else {
        let transactionResult = executeAsync(
            updatePatientExpression,
            &[
                patient.id.as_ref().unwrap(),
                &patient.first_name,
                &patient.last_name,
                &patient.primary_hospital_id,
                &date,
                &sex,
            ],
            transaction
        ).await?;
        *affectedRows += transactionResult.rows_affected();
    }

    let patients = [patient.clone()];
    let patient_ids: BTreeSet<String> = patients
        .iter()
        .map(|p| p.id.as_ref().unwrap().clone())
        .collect();

    let sql_identifier_query = GetQueryExpression(
        &QueryType::QueryPatientIdentifierListResultData.to_string()
    ).ok_or_else(|| {
        WeldsError::Other(
            anyhow!("Query expression for batch patient identifier loading not found.")
        )
    })?;

    let joined_ids = patient_ids
        .iter()
        .map(|x| format!("'{}'", x.to_string()))
        .collect::<Vec<_>>()
        .join(",");

    let query = sql_identifier_query.format(&[&joined_ids]);
    let patientIdentifiers = fetchDataAsync::<PatientIdentifierListResultData>(
        &query,
        &[],
        transaction
    ).await?;

    if patient.identifiers.is_some() && !patient.identifiers.as_ref().unwrap().is_empty() {
        let patIdentifiers = patient.identifiers.as_ref().unwrap();
        for identifier in patIdentifiers.iter() {
            let transactionResult;
            let foundPatientIdentifier = patientIdentifiers
                .iter()
                .enumerate()
                .find(|item| {
                    item.1.identifier_type.as_ref().unwrap().eq(&identifier.identifierType)
                });
            if foundPatientIdentifier.is_none() {
                transactionResult = executeAsync(
                    insertPatientIdentifierExpression,
                    &[
                        patient.id.as_ref().unwrap(),
                        &identifier.identifierType,
                        &identifier.value,
                        user_id,
                    ],
                    transaction
                ).await?;
            } else {
                transactionResult = executeAsync(
                    updatePatientIdentifierExpression,
                    &[patient.id.as_ref().unwrap(), &identifier.identifierType, &identifier.value],
                    transaction
                ).await?;
            }
            *affectedRows += transactionResult.rows_affected();
        }
    }

    Ok(*affectedRows)
}

pub(crate) async fn InsertOrUpdatePatient(
    username: &str,
    expressions: &Vec<String>,
    repository: &mut Box<PersistDataRepository>,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let userExpression = GetQueryExpression(&QueryType::QueryUserByName.to_string()).unwrap();
    let user = fetchDataAsync::<DBUser>(
        &userExpression,
        &[&username.to_string()],
        transaction
    ).await?;

    if user.is_empty() {
        return Err(WeldsError::InsertFailed(format!("- '{}' not found", username)));
    }

    let ref userId = user.first().unwrap().id;

    let ref mut affectedRows = 0;
    let ref mut insertPatientExpression = String::default();
    let ref mut updatePatientExpression = String::default();
    let ref mut insertPatientIdentifierExpression = String::default();
    let ref mut updatePatientIdentifierExpression = String::default();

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
                _ => unimplemented!(),
            }
        }
    }

    let paramStr = first.0.trim().to_string();
    let params = paramStr.split_once(';').unwrap();
    let isNew = params.0.trim().to_lowercase().parse::<bool>().unwrap();

    let encodedJson = general_purpose::STANDARD.decode(&params.1);
    if let Ok(decodedJson) = encodedJson {
        let json = String::from_utf8(decodedJson).unwrap();
        let mut patientResult = serde_json::from_str::<PatientCore>(&json);
        if let Ok(patient) = patientResult.as_mut() {
            SavePatient(
                isNew,
                patient,
                userId,
                insertPatientExpression,
                updatePatientExpression,
                insertPatientIdentifierExpression,
                updatePatientIdentifierExpression,
                affectedRows,
                transaction
            ).await?;

            let usergroupSupport =
                Infrastructure::MainSetup::MainConfigFactory::getConfig().usergroupsupport;

            if usergroupSupport {
                let _ = Infrastructure::MainSetup::reorganizeUserGroups(false);
            }

            let ref elements = CreateUserGroupIds(usergroupSupport, username, transaction).await?;
            let result = read_patient_table(CREATED_BY_COLUMN, elements, transaction).await?;

            let foundPatient = result.iter().find(|p| p.id.eq(patient.id.as_ref().unwrap()));

            if foundPatient.is_some() {
                let persist = Box::new(PersistData {
                    data: Some(Box::new(patient.clone())),
                    error: None,
                });
                repository.persistence = Some(persist);
            }
        }
    }

    Ok(*affectedRows)
}
