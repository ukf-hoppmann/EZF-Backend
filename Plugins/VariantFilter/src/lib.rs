#![allow(non_snake_case)]

//! Plugin-local domain types for genetic variant filtering.

pub mod Application;
pub mod Domain;

#[cfg(feature = "dynamic_plugin")]
use Application::{
    cache::{ InMemorySnvCache, SnvCacheStore },
    load::{ SnvLoadCommand, SnvLoadTicket, build_not_loaded_response, publish_loaded },
};
#[cfg(feature = "dynamic_plugin")]
use Common::Interfaces::IDynamic::IDynamic;
#[cfg(feature = "dynamic_plugin")]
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
#[cfg(feature = "dynamic_plugin")]
use Infrastructure::MainSetup::prepareStartup;
#[cfg(feature = "dynamic_plugin")]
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
#[cfg(feature = "dynamic_plugin")]
use serde::{ Deserialize, Serialize };
#[cfg(feature = "dynamic_plugin")]
use serde_json::Value;
#[cfg(feature = "dynamic_plugin")]
use std::{ any::Any, collections::HashSet, sync::OnceLock };
#[cfg(feature = "dynamic_plugin")]
use uuid::Uuid;

#[cfg(feature = "dynamic_plugin")]
pub const BEGIN_SNV_LOAD: &str = "BeginSnvLoad";
#[cfg(feature = "dynamic_plugin")]
pub const PUBLISH_SNV_LOAD: &str = "PublishSnvLoad";
#[cfg(feature = "dynamic_plugin")]
pub const ABORT_SNV_LOAD: &str = "AbortSnvLoad";
#[cfg(feature = "dynamic_plugin")]
pub const CLEAR_SNV_CACHE: &str = "ClearSnvCache";
#[cfg(feature = "dynamic_plugin")]
pub const GET_SNV_CACHE: &str = "GetSnvCache";

#[cfg(feature = "dynamic_plugin")]
static SNV_CACHE: OnceLock<InMemorySnvCache> = OnceLock::new();

#[cfg(feature = "dynamic_plugin")]
fn snv_cache() -> &'static InMemorySnvCache {
    SNV_CACHE.get_or_init(InMemorySnvCache::default)
}

#[cfg(feature = "dynamic_plugin")]
#[derive(Debug, Deserialize)]
struct PluginEnvelope {
    operation: String,
    payload: Value,
}

#[cfg(feature = "dynamic_plugin")]
#[derive(Debug, Deserialize)]
struct BeginRequest {
    session_key: String,
    user_id: String,
    patient_ids: Vec<Uuid>,
}

#[cfg(feature = "dynamic_plugin")]
#[derive(Debug, Deserialize)]
struct ClearRequest {
    session_key: String,
}

#[cfg(feature = "dynamic_plugin")]
#[derive(Debug, Deserialize)]
struct CacheRequest {
    session_key: String,
    user_id: String,
}

#[cfg(feature = "dynamic_plugin")]
#[derive(Debug, Serialize)]
struct Acknowledgement {
    status: &'static str,
}

#[cfg(feature = "dynamic_plugin")]
struct VariantFilterResponse {
    repository: ResultDataRepository,
}

#[cfg(feature = "dynamic_plugin")]
impl IResponse for VariantFilterResponse {
    fn hasRepository(&self) -> bool {
        true
    }

    fn getRepository(&self) -> &dyn IDataRepository {
        &self.repository
    }
}

#[cfg(feature = "dynamic_plugin")]
#[repr(C)]
#[repr(align(1))]
#[derive(Debug, Default, Clone)]
pub struct VariantFilterPlugin {
    loaded: bool,
    request: Option<String>,
}

#[cfg(feature = "dynamic_plugin")]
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

#[cfg(feature = "dynamic_plugin")]
impl IDynamic for VariantFilterPlugin {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[cfg(feature = "dynamic_plugin")]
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

#[cfg(feature = "dynamic_plugin")]
impl IDomain for VariantFilterPlugin {
    fn apply(&mut self, user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        self.execute(user)
    }

    fn getOperation(&mut self) -> Option<Box<dyn IOperation>> {
        Some(self.to_op_box())
    }
}

#[cfg(feature = "dynamic_plugin")]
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

#[cfg(feature = "dynamic_plugin")]
#[must_use]
pub fn CreatePlugin() -> Box<dyn IPlugin> {
    let _ = prepareStartup();
    Box::new(VariantFilterPlugin::default())
}

#[cfg(feature = "dynamic_plugin")]
declare_plugin!(CreatePlugin);
