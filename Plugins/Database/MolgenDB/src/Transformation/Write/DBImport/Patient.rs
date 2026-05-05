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
/// - Calls `SavePatient` to persist the patient data.
/// - Returns the patient ID on success.
use crate::DataAccess::SqlScripts::GetWriteExpression;
use crate::InternalData::users::DBUser;
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    InternalData::Scheme::PatientResultData,
    Transformation::Write::PatientUpdater::SavePatient,
};
use serde::{ Deserialize, Serialize };
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::{ executeAsync, fetchDataAsync };
use Entities::Data::PatientCore::PatientCore;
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
        let expression = GetQueryExpression(
            &QueryType::QueryPatientResultData.to_string()
        ).unwrap();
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
                let userExpression = GetQueryExpression(
                    &QueryType::QueryUserById.to_string()
                ).unwrap();
                let foundUser = fetchDataAsync::<DBUser>(
                    &userExpression,
                    &[&creator.id],
                    transaction
                ).await?;
                if foundUser.is_empty() {
                    let insertuserExpression = GetWriteExpression(
                        &WriteToDBType::InsertUser.to_string()
                    ).unwrap();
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

        SavePatient(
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
