/// Loads a patient from a JSON string, updates or inserts the patient record in the database,
/// and returns the patient's ID as a `String`.
///
/// # Arguments
///
/// * `json` - A JSON string representing the patient data.
/// * `userId` - The ID of the user performing the operation.
/// * `insertPatientExpression` - SQL expression for inserting a new patient.
/// * `updatePatientExpression` - SQL expression for updating an existing patient.
/// * `insertPatientIdentifierExpression` - SQL expression for inserting a new patient identifier.
/// * `updatePatientIdentifierExpression` - SQL expression for updating an existing patient identifier.
/// * `affectedRows` - A mutable reference to a counter for the number of affected rows.
/// * `transaction` - A reference to the database transaction client.
///
/// # Returns
///
/// Returns a `Result` containing the patient's ID as a `String` on success, or a `WeldsError` on failure.
///
/// # Errors
///
/// Returns a `WeldsError` if deserialization fails, if the database operation fails,
/// or if a fatal error occurs during the process.
///
/// # Example
///
/// ```ignore
/// let patient_id = LoadPatient(
///     json_str,
///     &user_id,
///     insert_expr,
///     update_expr,
///     insert_id_expr,
///     update_id_expr,
///     &mut affected_rows,
///     transaction,
/// ).await?;
/// ```
use crate::DataAccess::SqlScripts::GetWriteExpression;
use crate::InternalData::users::DBUser;
use crate::Transformation::Write::DBImport::DatasetImporter::Creator;
use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::PatientResultData,
    Transformation::Write::PatientUpdater::SavePatient,
};
use serde::{Deserialize, Serialize};
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::{executeAsync, fetchDataAsync};
use Entities::Data::PatientCore::PatientCore;
use Infrastructure::Datasource::{QueryType, WriteToDBType};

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
    userId: &mut String,
    insertPatientExpression: &str,
    updatePatientExpression: &str,
    insertPatientIdentifierExpression: &str,
    updatePatientIdentifierExpression: &str,
    affectedRows: &mut u64,
    transaction: &dyn Client,
) -> anyhow::Result<String, WeldsError> {
    let mut patientResult = serde_json::from_str::<PatientCreatorCombined>(json);
    if let Ok(patientRef) = patientResult.as_mut() {
        let ref mut patient = patientRef.patient.dataassoc;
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
            let patientId = match patient.id.as_ref() {
                Some(id) => Some(id.clone()),
                None => Some(uuid::Uuid::new_v4().to_string()),
            };
            patient.id = patientId;
        } else {
            patient.id = Some(patients.first().unwrap().id.clone());
        }

        *userId = match &patientRef.createdBy {
            Some(creator) => {
                let userExpression =
                    GetQueryExpression(&QueryType::QueryUserById.to_string()).unwrap();
                let foundUser =
                    fetchDataAsync::<DBUser>(&userExpression, &[&creator.id], transaction).await?;
                if foundUser.is_empty() {
                    let insertuserExpression =
                        GetWriteExpression(&WriteToDBType::InsertUser.to_string()).unwrap();
                    executeAsync(
                        &insertuserExpression,
                        &[
                            &creator.id,
                            &creator.username,
                            &creator.first_name,
                            &creator.last_name,
                            &creator.api_key,
                            userId,
                        ],
                        transaction,
                    )
                    .await?;
                }
                creator.id.clone()
            }
            None => userId.clone(),
        };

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

        return Ok(patient.id.as_ref().unwrap().clone());
    } else if let Err(e) = patientResult {
        return Err(WeldsError::InsertFailed(format!("- {}", e)));
    }

    Err(WeldsError::InsertFailed("- Fatal error".to_string()))
}
