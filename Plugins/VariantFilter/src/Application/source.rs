/// Extracts the result payload from a plugin response.
///
/// # Arguments
///
/// * `response` - A boxed response object implementing `IResponse` interface
///
/// # Returns
///
/// Returns `Ok(String)` containing the JSON-encoded result if the response is valid and successful,
/// or `Err(String)` if:
/// - The response has no repository
/// - The repository is an error repository (returns detailed or user message)
/// - JSON serialization/deserialization fails
///
/// # Errors
///
/// This function will return an error if:
/// - `response.hasRepository()` returns false
/// - The response repository type is `ERRORREPO`
/// - JSON encoding/decoding operations fail
use crate::Application::load::SnvLoadSource;
use Entities::{
    Data::{ Error::ErrorData, Result::ResultData, SnvLoad::SnvLoadReadResult },
    Interfaces::{ KindOfDataAccessType, KindOfRepoType, KindOfUserFunction },
};
use Infrastructure::{ Datasource::KindOfDatabase };
use UseCases::{ Operation::KindOfOperation, Protocol::Builder::ProtocolBuilder };
use uuid::Uuid;

fn result_payload(
    response: Box<dyn UseCases::Interfaces::IResponse::IResponse>
) -> Result<String, String> {
    if !response.hasRepository() {
        return Err("plugin response has no repository".to_owned());
    }

    let repository = response.getRepository();
    let encoded = repository.to_json(true).map_err(|error| error.to_string())?;
    if repository.getType() == KindOfRepoType::ERRORREPO {
        let error = serde_json
            ::from_str::<ErrorData>(&encoded)
            .map_err(|decode_error| decode_error.to_string())?;
        return Err(error.detailedMessage.unwrap_or(error.userMessage));
    }

    let result = serde_json::from_str::<ResultData>(&encoded).map_err(|error| error.to_string())?;
    Ok(result.result)
}

#[derive(Debug, Default)]
pub struct MolgenSnvSource;

impl SnvLoadSource for MolgenSnvSource {
    fn load(&self, user_id: &str, patient_ids: &[Uuid]) -> Result<SnvLoadReadResult, String> {
        let database = KindOfDatabase::MolgenDB.to_string();
        let encoded_patient_ids = serde_json
            ::to_string(patient_ids)
            .map_err(|error| error.to_string())?;
        let protocol = ProtocolBuilder::new(
            KindOfUserFunction::SNVLOAD,
            KindOfRepoType::RESULTREPO,
            KindOfDataAccessType::DATABASE,
            KindOfOperation::Load,
            &format!("{database}|{encoded_patient_ids}")
        ).build();

        let callback =
            Infrastructure::BuildOperationHandler as UseCases::Plugin::Factory::BuildOperationHandling;

        let response = UseCases::apply_patient_manager(
            user_id,
            &database,
            None,
            &protocol,
            callback
        ).map_err(|error| error.to_string())?;

        let payload = result_payload(response)?;
        serde_json::from_str(&payload).map_err(|error| error.to_string())
    }
}
