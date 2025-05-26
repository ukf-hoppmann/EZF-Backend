/// This module imports necessary components for patient update operations:
/// - `GetQueryExpression` and `GetWriteExpression` from `DataAccess::SqlScripts` for handling SQL queries and write expressions.
/// - `DBUser` from `InternalData::users` for user-related database operations.
/// - `PatientIdentifierListResultData` from `InternalData::Scheme` for managing patient identifier list results.
use crate::{
    DataAccess::SqlScripts::{GetQueryExpression, GetWriteExpression},
    InternalData::{users::DBUser, Scheme::PatientIdentifierListResultData},
};
use base64::{engine::general_purpose, Engine};
use chrono::NaiveDate;
use welds::{Client, WeldsError};
use Common::Database::MsSql::ConnectionFactory::{executeAsync, fetchData, fetchDataAsync};
use Entities::Data::PatientCore::{PatientCore, Sex};
use Infrastructure::Datasource::{QueryType, WriteToDBType};

pub(crate) async fn InsertOrUpdatePatient(
    expressions: &Vec<String>,
    transaction: &dyn Client,
) -> anyhow::Result<u64, WeldsError> {
    let userExpression = GetQueryExpression(&QueryType::QueryUser.to_string()).unwrap();
    let user = fetchData::<DBUser>(
        &userExpression,
        &[&crate::CURRENT_USERNAME.to_string()],
        transaction,
    )?;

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
        let patientResult = serde_json::from_str::<PatientCore>(&json);
        if let Ok(patient) = patientResult.as_ref() {
            // let originalPatientId = match patient.id {
            //     Some(ref id) => id.clone(),
            //     None => String::default(),
            // };

            let sex;
            match patient.sex {
                Sex::Male => sex = "m".to_string(),
                Sex::Female => sex = "f".to_string(),
                Sex::Unknown => sex = "u".to_string(),
            }

            let mut date = NaiveDate::default();
            if let Some(dateStr) = patient.birth_date.as_str() {
                date = match chrono::NaiveDate::parse_from_str(dateStr, "%Y-%m-%d") {
                    Ok(date) => date.clone(),
                    Err(_) => return Err(WeldsError::InsertFailed("Invalid date".to_string())),
                };
            }

            if isNew {
                let transactionResult = executeAsync(
                    insertPatientExpression,
                    &[
                        patient.id.as_ref().unwrap(),
                        &patient.first_name,
                        &patient.last_name,
                        &patient.primary_hospital_id,
                        &date,
                        &sex,
                        userId,
                    ],
                    transaction,
                )
                .await?;
                *affectedRows += transactionResult.rows_affected();
                // let expression =
                //     GetQueryExpression(&QueryType::QueryPatientResultData.to_string()).unwrap();
                // let patients = fetchDataAsync::<PatientResultData>(
                //     &expression,
                //     &[
                //         &patient.first_name,
                //         &patient.last_name,
                //         &patient.primary_hospital_id,
                //         &date,
                //         &sex,
                //     ],
                //     transaction,
                // )
                // .await?;
                // patient.id = Some(patients.first().unwrap().id.clone());
            } else {
                //patient.id = Some(originalPatientId);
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
                GetQueryExpression(&QueryType::QueryPatientIdentifierListResultData.to_string())
                    .unwrap();
            let patientIdentifiers = fetchDataAsync::<PatientIdentifierListResultData>(
                &expression,
                &[patient.id.as_ref().unwrap(), userId],
                transaction,
            )
            .await?;
            for identifier in patient.identifiers.iter() {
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
    }

    Ok(*affectedRows)
}
