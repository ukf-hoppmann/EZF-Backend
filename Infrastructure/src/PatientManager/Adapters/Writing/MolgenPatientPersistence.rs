//! MolgenDB adapter for the PatientManager patient-persistence source port.
//!
//! This is a parallel migration path. The legacy `SINGLEPATIENT` implementation in MolgenDB is
//! deliberately left intact and continues to support the protocol/repository flow.

use UseCases::PatientManager::Application::persist_patient::{
    PatientPersistenceSource,
    PersistPatientRequest,
};
use Common::Database::read_sql_asset;
use DatabaseContracts::{
    DatabaseExecutionContext,
    DatabaseParameter,
    DatabaseRequest,
    DatabaseResponse,
    DatabaseType,
    DatabaseValue,
    ExecuteRequest,
    QueryRequest,
    ResultColumn,
};
use Entities::Data::PatientCore::{ PatientCore, Sex };
use rust_embed::RustEmbed;
use serde_json::Value;
use uuid::Uuid;

#[derive(RustEmbed)]
#[folder = "src/PatientManager/sql/"]
struct SqlAssets;

const DATABASE_PLUGIN: &str = "MolgenDB";
const PERSIST_PATIENT_SQL: &str = "persist_patient.sql";

#[derive(Debug, Default)]
pub(crate) struct MolgenPatientPersistence;

fn parse_date_of_birth(value: &Value, is_new: bool) -> Result<Option<chrono::NaiveDate>, String> {
    let Some(value) = value.as_str() else {
        if is_new {
            return Err("date_of_birth is required for a new patient".to_owned());
        }
        return Ok(None);
    };

    if let Ok(date) = chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d") {
        return Ok(Some(date));
    }

    if let Ok(datetime) = chrono::NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S%.fZ") {
        return Ok(Some(datetime.date()));
    }

    Err("Invalid date".to_owned())
}

fn sex_value(sex: &Sex) -> &'static str {
    match sex {
        Sex::Male => "m",
        Sex::Female => "f",
        Sex::Unknown => "u",
    }
}

fn build_execute_request(
    user_id: &str,
    request: &PersistPatientRequest
) -> Result<ExecuteRequest, String> {
    let statement = read_sql_asset::<SqlAssets>(PERSIST_PATIENT_SQL).ok_or_else(||
        format!("PatientManager SQL asset '{PERSIST_PATIENT_SQL}' is missing")
    )?;

    let patient_id = request.patient.id
        .as_deref()
        .ok_or_else(|| "patient id is required".to_owned())?;
    let patient_id = patient_id
        .parse::<Uuid>()
        .map_err(|error| format!("patient id is not a valid UUID: {error}"))?;

    let date_of_birth = parse_date_of_birth(&request.patient.date_of_birth, request.is_new)?;
    let identifiers_json = match request.patient.identifiers.as_ref() {
        Some(identifiers) if !identifiers.is_empty() =>
            serde_json
                ::to_string(identifiers)
                .map_err(|error| format!("Failed to serialize patient identifiers: {error}"))?,
        _ => "[]".to_owned(),
    };

    let date_parameter = match date_of_birth {
        Some(date) => DatabaseParameter::new(DatabaseValue::Date(date)),
        None => DatabaseParameter::new(DatabaseValue::Null(DatabaseType::Date)),
    };

    Ok(ExecuteRequest {
        statement,
        parameters: vec![
            DatabaseParameter::new(DatabaseValue::Text(user_id.to_owned())),
            DatabaseParameter::new(DatabaseValue::Bool(request.is_new)),
            DatabaseParameter::new(DatabaseValue::Uuid(patient_id)),
            DatabaseParameter::new(DatabaseValue::Text(request.patient.first_name.clone())),
            DatabaseParameter::new(DatabaseValue::Text(request.patient.last_name.clone())),
            DatabaseParameter::new(
                DatabaseValue::Text(request.patient.primary_hospital_id.clone())
            ),
            date_parameter,
            DatabaseParameter::new(DatabaseValue::Text(sex_value(&request.patient.sex).to_owned())),
            DatabaseParameter::new(DatabaseValue::Text(identifiers_json))
        ],
        context: DatabaseExecutionContext::for_actor(user_id),
    })
}

fn execute_database(request: ExecuteRequest, operation: &str) -> Result<(), String> {
    let plugin_dir = UseCases::GetPluginDatabaseConfigPath(DATABASE_PLUGIN)
        .to_string_lossy()
        .to_string();
    if
        !UseCases::Plugin::Factory
            ::load_plugin_if_missing(DATABASE_PLUGIN, &plugin_dir)
            .map_err(|error| error.to_string())?
    {
        return Err(format!("MolgenDB plugin is not loaded for {operation}"));
    }

    let response = UseCases::Plugin::Factory
        ::with_plugin_by_name(DATABASE_PLUGIN, |plugin| {
            plugin.execute_database(DatabaseRequest::Execute(request))
        })
        .ok_or_else(|| format!("MolgenDB plugin is not loaded for {operation}"))?
        .map_err(|error| error.to_string())?;

    match response {
        DatabaseResponse::Execute(_) => Ok(()),
        DatabaseResponse::Query(_) =>
            Err(format!("MolgenDB returned a query result for {operation}")),
    }
}

fn build_verification_query(patient_id: Uuid) -> QueryRequest {
    QueryRequest {
        statement: "SELECT id FROM patients WHERE id = @p1".to_owned(),
        parameters: vec![DatabaseParameter::new(DatabaseValue::Uuid(patient_id))],
        columns: vec![ResultColumn::new("id", DatabaseType::Uuid)],
    }
}

fn execute_verification_query(request: QueryRequest) -> Result<bool, String> {
    let plugin_dir = UseCases::GetPluginDatabaseConfigPath(DATABASE_PLUGIN)
        .to_string_lossy()
        .to_string();
    if
        !UseCases::Plugin::Factory
            ::load_plugin_if_missing(DATABASE_PLUGIN, &plugin_dir)
            .map_err(|error| error.to_string())?
    {
        return Err("MolgenDB plugin is not loaded for patient verification".to_owned());
    }

    let response = UseCases::Plugin::Factory
        ::with_plugin_by_name(DATABASE_PLUGIN, |plugin| {
            plugin.execute_database(DatabaseRequest::Query(request))
        })
        .ok_or_else(|| "MolgenDB plugin is not loaded for patient verification".to_owned())?
        .map_err(|error| error.to_string())?;

    match response {
        DatabaseResponse::Query(result) => Ok(!result.rows.is_empty()),
        DatabaseResponse::Execute(_) => {
            Err("MolgenDB returned an execution result for patient verification".to_owned())
        }
    }
}

impl PatientPersistenceSource for MolgenPatientPersistence {
    fn persist_patient(
        &self,
        user_id: &str,
        request: &PersistPatientRequest
    ) -> Result<PatientCore, String> {
        let patient_id = request.patient.id
            .as_deref()
            .ok_or_else(|| "patient id is required".to_owned())?
            .parse::<Uuid>()
            .map_err(|error| format!("patient id is not a valid UUID: {error}"))?;

        execute_database(build_execute_request(user_id, request)?, "patient persistence")?;

        if !execute_verification_query(build_verification_query(patient_id))? {
            return Err(format!("patient '{patient_id}' was not found after persistence"));
        }

        Ok(request.patient.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Entities::Data::PatientCore::Identifier;

    fn patient() -> PatientCore {
        PatientCore {
            id: Some("11111111-1111-1111-1111-111111111111".to_owned()),
            first_name: "Jane".to_owned(),
            last_name: "Doe".to_owned(),
            primary_hospital_id: "hospital-1".to_owned(),
            date_of_birth: serde_json::json!("1980-01-02"),
            sex: Sex::Female,
            identifiers: Some(
                vec![Identifier {
                    identifierType: "patient-number".to_owned(),
                    value: Some("P-123".to_owned()),
                }]
            ),
        }
    }

    #[test]
    fn builds_execute_request_with_typed_parameters() {
        let request = PersistPatientRequest {
            is_new: true,
            patient: patient(),
        };

        let execute = build_execute_request("user-1", &request).expect(
            "embedded patient persistence SQL must exist"
        );

        assert_eq!(execute.parameters.len(), 9);
        assert_eq!(execute.context.actor.as_deref(), Some("user-1"));
        assert!(
            matches!(&execute.parameters[0].value, DatabaseValue::Text(value) if value == "user-1")
        );
        assert!(matches!(&execute.parameters[1].value, DatabaseValue::Bool(true)));
        assert!(
            matches!(&execute.parameters[2].value, DatabaseValue::Uuid(value) if value.to_string() == "11111111-1111-1111-1111-111111111111")
        );
        assert!(
            matches!(&execute.parameters[6].value, DatabaseValue::Date(value) if value.to_string() == "1980-01-02")
        );
        assert!(matches!(&execute.parameters[7].value, DatabaseValue::Text(value) if value == "f"));
        assert!(
            matches!(&execute.parameters[8].value, DatabaseValue::Text(value) if value.contains("patient-number") && value.contains("P-123"))
        );
        assert!(execute.statement.contains("BEGIN TRY"));
        assert!(execute.statement.contains("OPENJSON"));
        assert!(execute.statement.contains("patient_identifiers"));
        assert!(!execute.statement.contains("COMMIT TRANSACTION"));
    }

    #[test]
    fn missing_identifiers_are_encoded_as_an_empty_array() {
        let mut patient = patient();
        patient.identifiers = None;
        let request = PersistPatientRequest { is_new: false, patient };

        let execute = build_execute_request("user-1", &request).expect(
            "patient persistence SQL must be buildable without identifiers"
        );

        assert!(
            matches!(&execute.parameters[8].value, DatabaseValue::Text(value) if value == "[]")
        );
    }

    #[test]
    fn existing_patient_may_have_no_birth_date() {
        let mut patient = patient();
        patient.date_of_birth = Value::Null;
        let request = PersistPatientRequest { is_new: false, patient };

        let execute = build_execute_request("user-1", &request).expect(
            "existing patients may omit the birth date"
        );

        assert!(matches!(execute.parameters[6].value, DatabaseValue::Null(DatabaseType::Date)));
    }

    #[test]
    fn new_patient_requires_a_birth_date() {
        let mut patient = patient();
        patient.date_of_birth = Value::Null;
        let request = PersistPatientRequest { is_new: true, patient };

        let error = build_execute_request("user-1", &request).expect_err(
            "new patients require a birth date"
        );
        assert!(error.contains("date_of_birth is required"));
    }

    #[test]
    fn missing_patient_id_is_rejected_before_database_access() {
        let mut patient = patient();
        patient.id = None;
        let request = PersistPatientRequest { is_new: false, patient };

        let error = build_execute_request("user-1", &request).expect_err(
            "patient id must be required"
        );
        assert_eq!(error, "patient id is required");
    }

    #[test]
    fn verification_query_is_parameterized() {
        let id: Uuid = "11111111-1111-1111-1111-111111111111".parse().unwrap();
        let query = build_verification_query(id);

        assert_eq!(query.parameters.len(), 1);
        assert_eq!(query.statement, "SELECT id FROM patients WHERE id = @p1");
        assert_eq!(query.columns[0], ResultColumn::new("id", DatabaseType::Uuid));
    }
}
