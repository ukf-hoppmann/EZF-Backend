#![allow(non_snake_case)]

/// # VariantFilter Plugin
///
/// A plugin for managing SNV (Single Nucleotide Variant) load operations and caching.
///
/// ## Operations
///
/// - `BeginSnvLoad`: Initiates a new SNV load session for specified patients
/// - `PublishSnvLoad`: Publishes SNV analysis selections and persists cached data
/// - `AbortSnvLoad`: Cancels an in-progress SNV load session
/// - `ClearSnvCache`: Clears cached SNV data for a session
/// - `GetSnvCache`: Retrieves cached SNV data for a session
///
/// ## Cache Management
///
/// Uses a thread-safe, static in-memory cache (`OnceLock<InMemorySnvCache>`) to store
/// SNV load sessions across requests. Each session is keyed by `session_key` and tracks
/// load status, patient IDs, and variant analysis data.
///
/// ## Security
///
/// All operations verify that the authenticated user matches the session owner via
/// `verify_user()` to prevent unauthorized access to SNV data.
///
/// ## Request/Response Flow
///
/// Requests are wrapped in a `PluginEnvelope` containing operation name and JSON payload.
/// Responses are serialized and wrapped in a `ResultDataRepository` through `IResponse`.
///
/// ## Validation
///
/// - Requires at least one patient ID for SNV loads
/// - Rejects duplicate patient IDs within a single load
/// - Validates that analysis selections match the original load ticket patients

pub mod Application;
pub mod Domain;

use Application::{
    cache::{ InMemorySnvCache, SnvCacheStore },
    load::{ SnvLoadCommand, SnvLoadTicket, build_not_loaded_response, publish_loaded },
};
use Common::Interfaces::IDynamic::IDynamic;
use Entities::{
    Data::SnvLoad::{ SnvCacheResponse, SnvLoadStatus },
    Interfaces::{
        IDataRepository::IDataRepository,
        KindOfDataAccessType,
        KindOfRepoType,
        KindOfUserFunction,
    },
    Repositories::ResultDataRepository::ResultDataRepository,
};
use Infrastructure::MainSetup::prepareStartup;
use UseCases::{
    Interfaces::{
        IDomain::IDomain,
        IOperation::IOperation,
        IPlugin::IPlugin,
        IResponse::IResponse,
    },
    Operation::KindOfOperation,
    Protocol::Builder::Protocol,
    declare_plugin,
};
use serde::{ Deserialize, Serialize };
use serde_json::Value;
use std::{ any::Any, collections::HashSet, sync::OnceLock };
use uuid::Uuid;

pub const BEGIN_SNV_LOAD: &str = "BeginSnvLoad";
pub const PUBLISH_SNV_LOAD: &str = "PublishSnvLoad";
pub const ABORT_SNV_LOAD: &str = "AbortSnvLoad";
pub const CLEAR_SNV_CACHE: &str = "ClearSnvCache";
pub const GET_SNV_CACHE: &str = "GetSnvCache";

static SNV_CACHE: OnceLock<InMemorySnvCache> = OnceLock::new();

fn snv_cache() -> &'static InMemorySnvCache {
    SNV_CACHE.get_or_init(InMemorySnvCache::default)
}

#[derive(Debug, Deserialize)]
struct PluginEnvelope {
    operation: String,
    payload: Value,
}

#[derive(Debug, Deserialize)]
struct BeginRequest {
    session_key: String,
    user_id: String,
    patient_ids: Vec<Uuid>,
}

#[derive(Debug, Deserialize)]
struct ClearRequest {
    session_key: String,
}

#[derive(Debug, Deserialize)]
struct CacheRequest {
    session_key: String,
    user_id: String,
}

#[derive(Debug, Serialize)]
struct Acknowledgement {
    status: &'static str,
}

struct VariantFilterResponse {
    repository: ResultDataRepository,
}

impl IResponse for VariantFilterResponse {
    fn hasRepository(&self) -> bool {
        true
    }

    fn getRepository(&self) -> &dyn IDataRepository {
        &self.repository
    }
}

#[repr(C)]
#[repr(align(1))]
#[derive(Debug, Default, Clone)]
pub struct VariantFilterPlugin {
    loaded: bool,
    request: Option<String>,
}

impl VariantFilterPlugin {
    fn result<T: Serialize>(value: &T) -> anyhow::Result<Box<dyn IResponse>> {
        let payload = serde_json::to_string(value)?;
        Ok(
            Box::new(VariantFilterResponse {
                repository: ResultDataRepository::new(&payload),
            })
        )
    }

    fn verify_user(expected: &str, actual: &str) -> anyhow::Result<()> {
        if expected == actual {
            Ok(())
        } else {
            Err(anyhow::anyhow!("SNV load session owner does not match authenticated user"))
        }
    }

    fn execute(&self, user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        let request = self.request
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("VariantFilter domainSetup() was not called"))?;
        let envelope: PluginEnvelope = serde_json::from_str(request)?;

        match envelope.operation.as_str() {
            BEGIN_SNV_LOAD => {
                let request: BeginRequest = serde_json::from_value(envelope.payload)?;
                Self::verify_user(&request.user_id, user)?;
                if request.patient_ids.is_empty() {
                    return Err(anyhow::anyhow!("SNV load requires at least one patient ID"));
                }
                let unique: HashSet<_> = request.patient_ids.iter().collect();
                if unique.len() != request.patient_ids.len() {
                    return Err(anyhow::anyhow!("SNV load contains duplicate patient IDs"));
                }
                let ticket = snv_cache().begin_load(
                    &request.session_key,
                    &request.user_id,
                    request.patient_ids
                )?;
                Self::result(&ticket)
            }
            PUBLISH_SNV_LOAD => {
                let command: SnvLoadCommand = serde_json::from_value(envelope.payload)?;
                Self::verify_user(&command.ticket.user_id, user)?;
                let selected_patients: Vec<_> = command.selections
                    .iter()
                    .map(|selection| selection.patient_id)
                    .collect();
                if selected_patients != command.ticket.patient_ids {
                    return Err(
                        anyhow::anyhow!(
                            "SNV analysis selections do not match the load ticket patients"
                        )
                    );
                }
                if command.selections.iter().any(|selection| selection.analysis_id.is_none()) {
                    snv_cache().abort_load(&command.ticket)?;
                    return Self::result(&build_not_loaded_response(&command));
                }
                Self::result(&publish_loaded(snv_cache(), command)?)
            }
            ABORT_SNV_LOAD => {
                let ticket: SnvLoadTicket = serde_json::from_value(envelope.payload)?;
                Self::verify_user(&ticket.user_id, user)?;
                snv_cache().abort_load(&ticket)?;
                Self::result(&(Acknowledgement { status: "aborted" }))
            }
            CLEAR_SNV_CACHE => {
                let request: ClearRequest = serde_json::from_value(envelope.payload)?;
                snv_cache().clear(&request.session_key)?;
                Self::result(&(Acknowledgement { status: "cleared" }))
            }
            GET_SNV_CACHE => {
                let request: CacheRequest = serde_json::from_value(envelope.payload)?;
                Self::verify_user(&request.user_id, user)?;
                let cache = snv_cache()
                    .current(&request.session_key)?
                    .map(|entry| {
                        if entry.user_id != request.user_id {
                            return Err(
                                anyhow::anyhow!(
                                    "SNV cache session owner does not match authenticated user"
                                )
                            );
                        }
                        Ok(SnvCacheResponse {
                            status: SnvLoadStatus::Loaded,
                            load_id: entry.load_id,
                            generation: entry.generation,
                            patient_ids: entry.patient_ids,
                            created_at: entry.created_at.to_string(),
                            raw_data: serde_json::to_value(entry.dataset.raw_data)?,
                            variant_map: serde_json::to_value(entry.dataset.variant_map)?,
                        })
                    })
                    .transpose()?;
                Self::result(&cache)
            }
            operation => Err(anyhow::anyhow!("unsupported VariantFilter operation {operation}")),
        }
    }
}

impl IDynamic for VariantFilterPlugin {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl IOperation for VariantFilterPlugin {
    fn apply(&mut self, user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        self.execute(user)
    }

    fn getDatasource(&self) -> Option<Box<dyn UseCases::Interfaces::IDataSource::IDataSource>> {
        None
    }

    fn to_op_box(&self) -> Box<dyn IOperation> {
        Box::new(self.clone())
    }
}

impl IDomain for VariantFilterPlugin {
    fn apply(&mut self, user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        self.execute(user)
    }

    fn getOperation(&mut self) -> Option<Box<dyn IOperation>> {
        Some(self.to_op_box())
    }
}

impl IPlugin for VariantFilterPlugin {
    fn to_box(&self) -> Box<dyn IPlugin> {
        Box::new(self.clone())
    }

    fn name(&self) -> String {
        "VariantFilter".to_owned()
    }

    fn on_load(&mut self) -> bool {
        self.loaded = true;
        true
    }

    fn on_unload(&mut self) -> bool {
        self.loaded = false;
        true
    }

    fn getDomain(&mut self) -> &mut dyn IDomain {
        self
    }

    fn domainSetup(&mut self, _path: Option<&str>, protocol: &Protocol) {
        self.request = Some(protocol.params.clone());
    }

    fn isLoaded(&self) -> bool {
        self.loaded
    }

    fn buildProtocol(&mut self, function: &str, params: &str) -> Protocol {
        let payload = serde_json
            ::from_str(params)
            .unwrap_or_else(|_| Value::String(params.to_owned()));
        let encoded =
            serde_json::json!({
            "operation": function,
            "payload": payload,
        }).to_string();

        Protocol::builder()
            .userfunction(KindOfUserFunction::SNVLOAD)
            .repoType(KindOfRepoType::RESULTREPO)
            .accesstype(KindOfDataAccessType::Unknown)
            .operation(KindOfOperation::Load)
            .args(&encoded)
            .build()
    }
}

#[must_use]
pub fn CreatePlugin() -> Box<dyn IPlugin> {
    let _ = prepareStartup();
    Box::new(VariantFilterPlugin::default())
}

declare_plugin!(CreatePlugin);
