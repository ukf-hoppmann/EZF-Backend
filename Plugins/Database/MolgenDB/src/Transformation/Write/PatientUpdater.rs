/// This module imports necessary components for patient update operations:
/// - `GetQueryExpression` and `GetWriteExpression` from `DataAccess::SqlScripts` for handling SQL queries and write expressions.
/// - `DBUser` from `InternalData::users` for user-related database operations.
/// - `PatientIdentifierListResultData` from `InternalData::Scheme` for managing patient identifier list results.
use crate::{
    DataAccess::SqlScripts::{GetQueryExpression, GetWriteExpression},
    InternalData::{users::DBUser, Scheme::PatientIdentifierListResultData},
    Transformation::Query::Patientlist::CreatePatientlist,
};
use base64::{engine::general_purpose, Engine};
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::{executeAsync, fetchDataAsync};
use Entities::{
    Data::{
        PatientCore::{PatientCore, Sex},
        PersistPatientCore::PersistPatientData,
    },
    Interfaces::IDataRepository::IDataRepository,
    Repositories::{
        CoreDataRepository::CoreDataRepository, PersistDataRepository::PersistDataRepository,
    },
};
use Infrastructure::Datasource::{QueryType, WriteToDBType};

pub(crate) async fn SavePatient(
    isNew: bool,
    patient: &mut PatientCore,
    userId: &String,
    insertPatientExpression: &str,
    updatePatientExpression: &str,
    insertPatientIdentifierExpression: &str,
    updatePatientIdentifierExpression: &str,
    affectedRows: &mut u64,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let sex;
    match patient.sex {
        Sex::Male => sex = "m".to_string(),
        Sex::Female => sex = "f".to_string(),
        Sex::Unknown => sex = "u".to_string(),
    }

    let mut date = None;
    if let Some(dateStr) = patient.date_of_birth.as_str() {
        date = match chrono::NaiveDate::parse_from_str(dateStr, "%Y-%m-%d") {
            Ok(date) => Some(date.clone()),
            Err(_) => None,
        };
        if date.is_none() {
            date = match chrono::NaiveDateTime::parse_from_str(dateStr, "%Y-%m-%dT%H:%M:%S%.fZ") {
                Ok(date) => Some(date.date()),
                Err(_) => return Err(WeldsError::InsertFailed("- Invalid date".to_string())),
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
                userId,
            ],
            transaction,
        )
        .await?;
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
            transaction,
        )
        .await?;
        *affectedRows += transactionResult.rows_affected();
    }

    let expression =
        GetQueryExpression(&QueryType::QueryPatientIdentifierListResultData.to_string()).unwrap();
    let patientIdentifiers = fetchDataAsync::<PatientIdentifierListResultData>(
        &expression,
        &[patient.id.as_ref().unwrap()],
        transaction,
    )
    .await?;

    if patient.identifiers.is_some() && !patient.identifiers.as_ref().unwrap().is_empty() {
        let patIdentifiers = patient.identifiers.as_ref().unwrap();
        for identifier in patIdentifiers.iter() {
            let transactionResult;
            let foundPatientIdentifier = patientIdentifiers.iter().enumerate().find(|item| {
                item.1
                    .identifier_type
                    .as_ref()
                    .unwrap()
                    .eq(&identifier.identifierType)
            });
            if foundPatientIdentifier.is_none() {
                transactionResult = executeAsync(
                    insertPatientIdentifierExpression,
                    &[
                        patient.id.as_ref().unwrap(),
                        &identifier.identifierType,
                        &identifier.value,
                        userId,
                    ],
                    transaction,
                )
                .await?;
            } else {
                transactionResult = executeAsync(
                    updatePatientIdentifierExpression,
                    &[
                        patient.id.as_ref().unwrap(),
                        &identifier.identifierType,
                        &identifier.value,
                    ],
                    transaction,
                )
                .await?;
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
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let userExpression = GetQueryExpression(&QueryType::QueryUserByName.to_string()).unwrap();
    let user =
        fetchDataAsync::<DBUser>(&userExpression, &[&username.to_string()], transaction).await?;

    if user.is_empty() {
        return Err(WeldsError::InsertFailed(format!(
            "- '{}' not found",
            username
        )));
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
                transaction,
            )
            .await?;
        }

        let params = format!(
            "{};{}",
            username,
            QueryType::QueryPatientIdentifierListResultData.to_string(),
        );

        let ref expressions = vec![params];

        let mut patientRepository = Box::new(CoreDataRepository::default());
        CreatePatientlist(expressions, &mut patientRepository, transaction).await?;

        if let Ok(json) = patientRepository.to_json(true) {
            let formsResult = serde_json::from_str::<Vec<PatientCore>>(&json);
            if let Ok(patient) = formsResult.as_ref() {
                let foundPatient = patient.iter().find(|p| {
                    p.id.as_ref()
                        .unwrap()
                        .eq(patientResult.as_ref().unwrap().id.as_ref().unwrap())
                });

                let persist = Box::new(PersistPatientData {
                    patient: Some(foundPatient.unwrap().clone()),
                    error: None,
                });

                repository.persistence = Some(persist);
            }
        }
    }

    Ok(*affectedRows)
}
