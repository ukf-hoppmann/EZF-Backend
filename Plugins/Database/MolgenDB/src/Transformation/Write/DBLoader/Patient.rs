/// Loads a patient from a JSON string, determines if the patient is new or existing,
/// and saves the patient data to the database accordingly.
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
/// Returns a `Result` containing the patient's ID as a `String` if successful,
/// or a `WeldsError` if an error occurs during the process.
///
/// # Errors
///
/// Returns an error if the JSON parsing fails, if the database query fails,
/// or if saving the patient fails.
///
/// # Example
///
/// ```rust
/// let result = LoadPatient(
///     json_str,
///     &user_id,
///     insert_expr,
///     update_expr,
///     insert_id_expr,
///     update_id_expr,
///     &mut affected_rows,
///     transaction,
/// ).await;
/// ```
use serde::{Deserialize, Serialize};
use welds::{Client, WeldsError};
use Common::Database::MsSql::ConnectionFactory::fetchDataAsync;
use Entities::Data::PatientCore::PatientCore;
use Infrastructure::Datasource::QueryType;

use crate::{
    DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::PatientResultData,
    Transformation::Write::PatientUpdater::SavePatient,
};

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(transparent)]
struct Patient {
    pub dataassoc: PatientCore,
}

pub(crate) async fn LoadPatient(
    json: &str,
    userId: &String,
    insertPatientExpression: &str,
    updatePatientExpression: &str,
    insertPatientIdentifierExpression: &str,
    updatePatientIdentifierExpression: &str,
    affectedRows: &mut u64,
    transaction: &dyn Client,
) -> anyhow::Result<String, WeldsError> {
    let mut patientResult = serde_json::from_str::<Patient>(json);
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

        return Ok(patient.id.as_ref().unwrap().clone());
    } else if let Err(e) = patientResult {
        return Err(WeldsError::InsertFailed(format!(
            "Failed to parse patient: {}",
            e
        )));
    }

    Err(WeldsError::InsertFailed(
        "Fatal error to parse patient data".to_string(),
    ))
}
