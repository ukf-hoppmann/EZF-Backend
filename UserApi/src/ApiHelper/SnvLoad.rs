//! Orchestration boundary for atomic session-scoped SNV loads.

use Entities::{
    Data::{
        Error::ErrorData,
        Result::ResultData,
        SnvLoad::{
            AnalysisSelection, SnvCacheResponse, SnvLoadCommand, SnvLoadReadResult,
            SnvLoadResponse, SnvLoadStatus, SnvLoadTicket, SnvLoadWarning, SnvLoadWarningCode,
        },
    },
    Interfaces::{KindOfDataAccessType, KindOfRepoType, KindOfUserFunction},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};
use std::time::Instant;
use uuid::Uuid;

const MOLGEN_PLUGIN: &str = "MolgenDB";
const VARIANT_FILTER_PLUGIN: &str = "VariantFilter";
const CACHE_CLEANUP_USER: &str = "session-cache-cleanup";

pub trait SnvLoadSource {
    fn load(&self, user_id: &str, patient_ids: &[Uuid]) -> Result<SnvLoadReadResult, String>;
}

pub trait SnvLoadLifecycle {
    fn begin(
        &self,
        session_key: &str,
        user_id: &str,
        patient_ids: &[Uuid],
    ) -> Result<SnvLoadTicket, String>;

    fn publish(&self, command: SnvLoadCommand) -> Result<SnvLoadResponse, String>;

    fn abort(&self, ticket: &SnvLoadTicket) -> Result<(), String>;

    fn clear(&self, session_key: &str) -> Result<(), String>;
}

pub fn session_cache_key(session_token: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(session_token.as_bytes()))
}

fn not_loaded_response(selections: &[AnalysisSelection]) -> SnvLoadResponse {
    let warnings = selections
        .iter()
        .filter(|selection| selection.analysis_id.is_none())
        .map(|selection| SnvLoadWarning {
            code: SnvLoadWarningCode::NoAnalysisFound,
            patient_id: selection.patient_id,
            analysis_id: None,
            message: format!(
                "Für Patient {} wurde keine Analyse gefunden. Der gesamte Load wurde nicht ausgeführt; der bisherige Cache bleibt unverändert.",
                selection.patient_id
            ),
        })
        .collect();

    SnvLoadResponse {
        status: SnvLoadStatus::NotLoaded,
        load_id: None,
        generation: None,
        patients: Vec::new(),
        variant_count: 0,
        annotation_names: Vec::new(),
        cache_size_bytes: None,
        duration_ms: 0,
        warnings,
    }
}

pub fn load_snvs_with(
    source: &dyn SnvLoadSource,
    lifecycle: &dyn SnvLoadLifecycle,
    session_key: &str,
    user_id: &str,
    patient_ids: &[Uuid],
) -> Result<SnvLoadResponse, String> {
    let started = Instant::now();
    let ticket = lifecycle.begin(session_key, user_id, patient_ids)?;
    let read_result = match source.load(user_id, patient_ids) {
        Ok(result) => result,
        Err(error) => {
            lifecycle
                .abort(&ticket)
                .map_err(|abort_error| format!("{error}; SNV abort failed: {abort_error}"))?;
            return Err(error);
        }
    };

    if read_result
        .selections
        .iter()
        .any(|selection| selection.analysis_id.is_none())
    {
        lifecycle.abort(&ticket)?;
        let mut response = not_loaded_response(&read_result.selections);
        response.duration_ms = started.elapsed().as_millis().min(u64::MAX as u128) as u64;
        return Ok(response);
    }

    let mut response = lifecycle.publish(SnvLoadCommand {
        ticket,
        raw_data: read_result.raw_data,
        selections: read_result.selections,
    })?;
    response.duration_ms = started.elapsed().as_millis().min(u64::MAX as u128) as u64;
    Ok(response)
}

fn result_payload(
    response: Box<dyn UseCases::Interfaces::IResponse::IResponse>,
) -> Result<String, String> {
    if !response.hasRepository() {
        return Err("plugin response has no repository".into());
    }
    let repository = response.getRepository();
    let encoded = repository
        .to_json(true)
        .map_err(|error| error.to_string())?;
    if repository.getType() == KindOfRepoType::ERRORREPO {
        let error = serde_json::from_str::<ErrorData>(&encoded)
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
        let encoded_patient_ids =
            serde_json::to_string(patient_ids).map_err(|error| error.to_string())?;
        let protocol = UseCases::Protocol::Builder::ProtocolBuilder::new(
            KindOfUserFunction::SNVLOAD,
            KindOfRepoType::RESULTREPO,
            KindOfDataAccessType::DATABASE,
            UseCases::Operation::KindOfOperation::Load,
            &format!("{MOLGEN_PLUGIN}|{encoded_patient_ids}"),
        )
        .build();
        let response = UseCases::ApplyPatientManager(
            user_id,
            MOLGEN_PLUGIN,
            None,
            &protocol,
            Infrastructure::BuildOperationHandler,
        )
        .map_err(|error| error.to_string())?;
        let payload = result_payload(response)?;
        serde_json::from_str(&payload).map_err(|error| error.to_string())
    }
}

#[derive(Debug, Default)]
pub struct PluginSnvLifecycle;

impl PluginSnvLifecycle {
    fn call<T: serde::Serialize, R: serde::de::DeserializeOwned>(
        user_id: &str,
        operation: &str,
        payload: &T,
    ) -> Result<R, String> {
        let encoded = serde_json::to_string(payload).map_err(|error| error.to_string())?;
        let response = UseCases::Plugin::Factory::apply_plugin(
            user_id,
            VARIANT_FILTER_PLUGIN,
            None,
            operation,
            &encoded,
        )
        .map_err(|error| error.to_string())?;
        let payload = result_payload(response)?;
        serde_json::from_str(&payload).map_err(|error| error.to_string())
    }

    pub fn current(session_key: &str, user_id: &str) -> Result<Option<SnvCacheResponse>, String> {
        #[derive(serde::Serialize)]
        struct CacheRequest<'a> {
            session_key: &'a str,
            user_id: &'a str,
        }

        Self::call(
            user_id,
            "GetSnvCache",
            &CacheRequest {
                session_key,
                user_id,
            },
        )
    }
}

impl SnvLoadLifecycle for PluginSnvLifecycle {
    fn begin(
        &self,
        session_key: &str,
        user_id: &str,
        patient_ids: &[Uuid],
    ) -> Result<SnvLoadTicket, String> {
        #[derive(serde::Serialize)]
        struct BeginRequest<'a> {
            session_key: &'a str,
            user_id: &'a str,
            patient_ids: &'a [Uuid],
        }

        Self::call(
            user_id,
            "BeginSnvLoad",
            &BeginRequest {
                session_key,
                user_id,
                patient_ids,
            },
        )
    }

    fn publish(&self, command: SnvLoadCommand) -> Result<SnvLoadResponse, String> {
        Self::call(&command.ticket.user_id, "PublishSnvLoad", &command)
    }

    fn abort(&self, ticket: &SnvLoadTicket) -> Result<(), String> {
        let _: serde_json::Value = Self::call(&ticket.user_id, "AbortSnvLoad", ticket)?;
        Ok(())
    }

    fn clear(&self, session_key: &str) -> Result<(), String> {
        #[derive(serde::Serialize)]
        struct ClearRequest<'a> {
            session_key: &'a str,
        }

        let _: serde_json::Value = Self::call(
            CACHE_CLEANUP_USER,
            "ClearSnvCache",
            &ClearRequest { session_key },
        )?;
        Ok(())
    }
}

pub fn load_snvs(
    session_key: &str,
    user_id: &str,
    patient_ids: &[Uuid],
) -> Result<SnvLoadResponse, String> {
    load_snvs_with(
        &MolgenSnvSource,
        &PluginSnvLifecycle,
        session_key,
        user_id,
        patient_ids,
    )
}

pub fn clear_session_cache(session_key: &str) -> Result<(), String> {
    PluginSnvLifecycle.clear(session_key)
}

pub fn clear_session_cache_for_token(session_token: &str) -> Result<(), String> {
    clear_session_cache(&session_cache_key(session_token))
}

pub fn current_session_cache(
    session_key: &str,
    user_id: &str,
) -> Result<Option<SnvCacheResponse>, String> {
    PluginSnvLifecycle::current(session_key, user_id)
}
