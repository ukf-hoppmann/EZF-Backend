//! Validation, warnings, and response construction for one SNV load.

use crate::{
    Application::cache::{SnvCacheError, SnvCacheStore},
    Domain::{SnvDataset, SnvRawData},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnvLoadStatus {
    Loaded,
    NotLoaded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SnvLoadWarningCode {
    TemporaryAnalysisAutoSelection,
    NoAnalysisFound,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalysisSelection {
    pub patient_id: Uuid,
    pub analysis_id: Option<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnvLoadWarning {
    pub code: SnvLoadWarningCode,
    pub patient_id: Uuid,
    pub analysis_id: Option<Uuid>,
    pub message: String,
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnvLoadResponse {
    pub status: SnvLoadStatus,
    pub load_id: Option<Uuid>,
    pub generation: Option<u64>,
    pub patients: Vec<AnalysisSelection>,
    pub variant_count: usize,
    pub annotation_names: Vec<String>,
    pub cache_size_bytes: Option<usize>,
    pub duration_ms: u64,
    pub warnings: Vec<SnvLoadWarning>,
}

#[derive(Debug)]
pub enum SnvLoadError {
    MissingRawData,
    InvalidRawData(serde_json::Error),
    InvalidModel(crate::Domain::SnvModelError),
    Cache(SnvCacheError),
}

impl std::fmt::Display for SnvLoadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingRawData => formatter.write_str("successful SNV load has no raw data"),
            Self::InvalidRawData(error) => write!(formatter, "invalid SNV raw-data transport: {error}"),
            Self::InvalidModel(error) => write!(formatter, "invalid SNV model: {error}"),
            Self::Cache(error) => write!(formatter, "SNV cache publication failed: {error}"),
        }
    }
}

impl std::error::Error for SnvLoadError {}

pub fn selection_warnings(command: &SnvLoadCommand) -> Vec<SnvLoadWarning> {
    command
        .selections
        .iter()
        .filter_map(|selection| {
            selection.analysis_id.map(|analysis_id| SnvLoadWarning {
                code: SnvLoadWarningCode::TemporaryAnalysisAutoSelection,
                patient_id: selection.patient_id,
                analysis_id: Some(analysis_id),
                message: format!(
                    "Für Patient {} wurde vorübergehend automatisch analyses[0] mit der Analyse-ID {} ausgewählt, weil die UI noch keine Analyseauswahl übermittelt.",
                    selection.patient_id, analysis_id
                ),
            })
        })
        .collect()
}

pub fn build_not_loaded_response(command: &SnvLoadCommand) -> SnvLoadResponse {
    let warnings = command
        .selections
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

pub fn publish_loaded(
    cache: &dyn SnvCacheStore,
    command: SnvLoadCommand,
) -> Result<SnvLoadResponse, SnvLoadError> {
    let raw_value = command.raw_data.clone().ok_or(SnvLoadError::MissingRawData)?;
    let raw_data: SnvRawData =
        serde_json::from_value(raw_value).map_err(SnvLoadError::InvalidRawData)?;
    let dataset = SnvDataset::try_from_raw_data(raw_data).map_err(SnvLoadError::InvalidModel)?;
    let footprint = dataset
        .serialized_footprint()
        .map_err(SnvLoadError::InvalidRawData)?;
    let variant_count = dataset.raw_data.variants.len();
    let annotation_names: Vec<String> = dataset
        .raw_data
        .annotations
        .values()
        .map(|annotation| annotation.annotation_name.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let warnings = selection_warnings(&command);
    let entry = cache
        .publish(
            command.ticket.clone(),
            command.ticket.patient_ids.clone(),
            dataset,
        )
        .map_err(SnvLoadError::Cache)?;

    Ok(SnvLoadResponse {
        status: SnvLoadStatus::Loaded,
        load_id: Some(entry.load_id),
        generation: Some(entry.generation),
        patients: command.selections,
        variant_count,
        annotation_names,
        cache_size_bytes: Some(footprint.combined_bytes),
        duration_ms: 0,
        warnings,
    })
}
