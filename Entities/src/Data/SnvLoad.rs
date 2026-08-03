//! Shared transport contract for the first session-scoped SNV load.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SnvLoadStatus {
    Loaded,
    NotLoaded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SnvLoadWarningCode {
    TemporaryAnalysisAutoSelection,
    NoAnalysisFound,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AnalysisSelection {
    #[schemars(with = "String")]
    pub patient_id: Uuid,
    #[schemars(with = "Option<String>")]
    pub analysis_id: Option<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SnvLoadWarning {
    pub code: SnvLoadWarningCode,
    #[schemars(with = "String")]
    pub patient_id: Uuid,
    #[schemars(with = "Option<String>")]
    pub analysis_id: Option<Uuid>,
    pub message: String,
}

/// Internal hand-off from the database plugin to the filtering plugin.
///
/// `raw_data` deliberately remains JSON at this plugin boundary. The
/// `VariantFilter` plugin is the owner of the typed authoritative model and
/// validates this payload before it can become a cache generation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SnvLoadReadResult {
    pub raw_data: Option<Value>,
    pub selections: Vec<AnalysisSelection>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnvLoadTicket {
    pub session_key: String,
    pub user_id: String,
    pub patient_ids: Vec<Uuid>,
    pub load_id: Uuid,
    pub attempt: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SnvLoadCommand {
    pub ticket: SnvLoadTicket,
    pub raw_data: Option<Value>,
    pub selections: Vec<AnalysisSelection>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SnvLoadResponse {
    pub status: SnvLoadStatus,
    #[schemars(with = "Option<String>")]
    pub load_id: Option<Uuid>,
    pub generation: Option<u64>,
    pub patients: Vec<AnalysisSelection>,
    pub variant_count: usize,
    pub annotation_names: Vec<String>,
    pub cache_size_bytes: Option<usize>,
    pub duration_ms: u64,
    pub warnings: Vec<SnvLoadWarning>,
}

/// Temporary diagnostic response exposing the current session-scoped cache.
///
/// This contract is intentionally limited to the validated raw dataset and
/// its derived variant map. It exists for Swagger-based integration testing
/// and is not intended to become the long-term filtered-data API.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SnvCacheResponse {
    pub status: SnvLoadStatus,
    #[schemars(with = "String")]
    pub load_id: Uuid,
    pub generation: u64,
    #[schemars(with = "Vec<String>")]
    pub patient_ids: Vec<Uuid>,
    pub created_at: String,
    pub raw_data: Value,
    pub variant_map: Value,
}
