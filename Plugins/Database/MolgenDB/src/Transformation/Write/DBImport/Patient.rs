/// Imports a patient record into the database, handling both new and existing patients.
///
/// # Arguments
///
/// * `json` - A JSON string representing the patient data and optional creator information.
/// * `userId` - A mutable reference to a string representing the user ID performing the import. This may be updated if a new creator is provided.
/// * `insertPatientExpression` - SQL expression for inserting a new patient.
/// * `updatePatientExpression` - SQL expression for updating an existing patient.
/// * `insertPatientIdentifierExpression` - SQL expression for inserting a new patient identifier.
/// * `updatePatientIdentifierExpression` - SQL expression for updating an existing patient identifier.
/// * `affectedRows` - A mutable reference to a u64 tracking the number of affected rows.
/// * `transaction` - A reference to the database client/transaction context.
///
/// # Returns
///
/// Returns a `Result` containing the patient ID as a `String` on success, or a `WeldsError` on failure.
///
/// # Errors
///
/// Returns an error if:
/// - The input JSON cannot be deserialized.
/// - Database queries or commands fail.
/// - Any other fatal error occurs during the import process.
///
/// # Behavior
///
/// - Deserializes the input JSON into a `PatientCreatorCombined` struct.
/// - Checks if the patient already exists in the database.
///   - If new, generates a new UUID for the patient ID.
///   - If existing, uses the existing patient ID.
/// - Handles the creator (user) information:
///   - If a creator is provided and does not exist in the database, inserts the new user.
///   - Updates the `userId` accordingly.
/// - Persists the imported patient and its identifiers.
/// - Returns the patient ID on success.
use crate::InternalData::users::DBUser;
use crate::InternalData::Scheme::{ PatientIdentifierListResultData, PatientResultData };
use crate::DataAccess::SqlAssets::{ get_query_expression, get_write_expression };
use serde::{ Deserialize, Serialize };
use std::collections::BTreeSet;
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::{ executeAsync, fetchDataAsync };
use Entities::Data::PatientCore::{ PatientCore, Sex };
use Infrastructure::Datasource::{ QueryType, WriteToDBType };
use crate::Transformation::Write::DBImport::Creator;

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(transparent)]
struct Patient {
    pub dataassoc: PatientCore,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PatientCreatorCombined {
    #[serde(flatten)]
    pub patient: Patient,
    pub createdBy: Option<Creator>,
}

pub(crate) async fn ImportPatient(
    json: &str,
    userId: &str,
    insertPatientExpression: &str,
    updatePatientExpression: &str,
    insertPatientIdentifierExpression: &str,
    updatePatientIdentifierExpression: &str,
    affectedRows: &mut u64,
    transaction: &dyn Client
) -> anyhow::Result<String, WeldsError> {
    let mut patientResult = serde_json::from_str::<PatientCreatorCombined>(json);
    if let Ok(patientRef) = patientResult.as_mut() {
        let ref mut patient = patientRef.patient.dataassoc;
        let expression = get_query_expression(QueryType::QueryPatientResultData)?;
        let patients = fetchDataAsync::<PatientResultData>(
            &expression,
            &[&patient.primary_hospital_id],
            transaction
        ).await?;

        let isNew = patients.is_empty();
        if isNew {
            let patientId = match patient.id.as_ref() {
                Some(id) => Some(id.clone()),
                None => Some(uuid::Uuid::new_v4().to_string()),
            };
            patient.id = patientId;
        } else {
            patient.id = Some(patients.first().unwrap().id.clone());
        }

        let foundUserId = match &patientRef.createdBy {
            Some(creator) => {
                let userExpression = get_query_expression(QueryType::QueryUserById)?;
                let foundUser = fetchDataAsync::<DBUser>(
                    &userExpression,
                    &[&creator.id],
                    transaction
                ).await?;
                if foundUser.is_empty() {
                    let insertuserExpression = get_write_expression(WriteToDBType::InsertUser)?;
                    executeAsync(
                        &insertuserExpression,
                        &[
                            &creator.id,
                            &creator.username,
                            &creator.first_name,
                            &creator.last_name,
                            &creator.api_key,
                            &userId.to_string(),
                        ],
                        transaction
                    ).await?;
                }
                creator.id.clone()
            }
            None => userId.to_string(),
        };

        save_imported_patient(
            isNew,
            patient,
            &foundUserId,
            insertPatientExpression,
            updatePatientExpression,
            insertPatientIdentifierExpression,
            updatePatientIdentifierExpression,
            affectedRows,
            transaction
        ).await?;

        return Ok(patient.id.as_ref().unwrap().clone());
    } else if let Err(e) = patientResult {
        return Err(WeldsError::InsertFailed(format!("- {}", e)));
    }

    Err(WeldsError::InsertFailed("- Fatal error".to_string()))
}

async fn save_imported_patient(
    is_new: bool,
    patient: &mut PatientCore,
    user_id: &str,
    insert_patient_expression: &str,
    update_patient_expression: &str,
    insert_patient_identifier_expression: &str,
    update_patient_identifier_expression: &str,
    affected_rows: &mut u64,
    transaction: &dyn Client
) -> anyhow::Result<u64, WeldsError> {
    let sex = match patient.sex {
        Sex::Male => "m".to_string(),
        Sex::Female => "f".to_string(),
        Sex::Unknown => "u".to_string(),
    };

    let user_id = user_id.to_string();

    let mut date = None;
    if let Some(date_str) = patient.date_of_birth.as_str() {
        date = match chrono::NaiveDate::parse_from_str(date_str, "%Y-%m-%d") {
            Ok(date) => Some(date),
            Err(_) => None,
        };
        if date.is_none() {
            date = match chrono::NaiveDateTime::parse_from_str(date_str, "%Y-%m-%dT%H:%M:%S%.fZ") {
                Ok(date) => Some(date.date()),
                Err(_) => {
                    return Err(WeldsError::InsertFailed("- Invalid date".to_string()));
                }
            };
        }
    }

    if is_new {
        let result = executeAsync(
            insert_patient_expression,
            &[
                patient.id.as_ref().unwrap(),
                &patient.first_name,
                &patient.last_name,
                &patient.primary_hospital_id,
                date.as_ref().unwrap(),
                &sex,
                &user_id,
            ],
            transaction
        ).await?;
        *affected_rows += result.rows_affected();
    } else {
        let result = executeAsync(
            update_patient_expression,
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
        *affected_rows += result.rows_affected();
    }

    let patient_ids: BTreeSet<String> = [patient.clone()]
        .iter()
        .map(|patient| patient.id.as_ref().unwrap().clone())
        .collect();

    let sql_identifier_query = get_query_expression(
        QueryType::QueryPatientIdentifierListResultData
    )?;
    let joined_ids = patient_ids
        .iter()
        .map(|id| format!("'{}'", id))
        .collect::<Vec<_>>()
        .join(",");
    let query = sql_identifier_query.replacen("{}", &joined_ids, 1);
    let patient_identifiers = fetchDataAsync::<PatientIdentifierListResultData>(
        &query,
        &[],
        transaction
    ).await?;

    if let Some(identifiers) = patient.identifiers.as_ref()
        && !identifiers.is_empty()
    {
        for identifier in identifiers {
            let found = patient_identifiers.iter().any(|existing| {
                existing.identifier_type
                    .as_ref()
                    .is_some_and(|identifier_type| identifier_type == &identifier.identifierType)
            });
            let result = if found {
                executeAsync(
                    update_patient_identifier_expression,
                    &[patient.id.as_ref().unwrap(), &identifier.identifierType, &identifier.value],
                    transaction
                ).await?
            } else {
                executeAsync(
                    insert_patient_identifier_expression,
                    &[
                        patient.id.as_ref().unwrap(),
                        &identifier.identifierType,
                        &identifier.value,
                        &user_id,
                    ],
                    transaction
                ).await?
            };
            *affected_rows += result.rows_affected();
        }
    }

    Ok(*affected_rows)
}
