/// Module for handling SNV (Single Nucleotide Variant) data loading operations.
///
/// This module defines the core data structures and enums used for managing SNV data loading,
/// caching, and analysis selection in the genomic data processing pipeline.
///
/// # Enums
///
/// - `SnvLoadStatus`: Represents whether SNV data has been loaded or not.
/// - `SnvLoadWarningCode`: Enum for different warning codes that can occur during SNV loading.
///
/// # Request Structures
///
/// - `LoadSnvDataRequest`: Request to load SNV data for specified patients.
/// - `GetSnvCacheRequest`: Request to retrieve cached SNV data.
///
/// # Response Structures
///
/// - `SnvLoadResponse`: Response containing loaded SNV data, variant information, and metadata.
/// - `SnvCacheResponse`: Response containing cached SNV data with generation and timestamp information.
///
/// # Internal Structures
///
/// - `AnalysisSelection`: Represents a patient and optional analysis selection.
/// - `SnvLoadWarning`: Warning information with code, patient ID, and description.
/// - `SnvLoadTicket`: Ticket tracking SNV load operations with retry attempts.
/// - `SnvLoadReadResult`: Raw data and analysis selections from a load operation.
/// - `SnvLoadCommand`: Command combining a ticket with data and selections for execution.
use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoadSnvDataRequest {
    pub session_key: String,
    pub user_id: String,
    pub patient_ids: Vec<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetSnvCacheRequest {
    pub session_key: String,
    pub user_id: String,
}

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
