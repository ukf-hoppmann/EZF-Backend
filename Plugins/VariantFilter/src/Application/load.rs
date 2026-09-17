/// Loads SNV (Single Nucleotide Variant) data from a source and publishes it to a cache.
///
/// This function orchestrates the entire SNV data loading workflow:
/// 1. Validates the load request against the authenticated user
/// 2. Initiates a cache transaction with a load ticket
/// 3. Retrieves raw SNV data from the provided source
/// 4. Validates that analysis selections match the requested patients
/// 5. Publishes the loaded data to the cache
///
/// # Arguments
///
/// * `source` - The data source implementation that provides SNV data
/// * `cache` - The cache store implementation for persisting loaded data
/// * `request` - The load request containing user ID, session key, and patient IDs
/// * `authenticated_user` - The currently authenticated user's ID for verification
///
/// # Returns
///
/// * `Ok(SnvLoadResponse)` - A response containing load status, variant count, annotation names,
///   and any warnings that occurred during the load process
/// * `Err(SnvLoadError)` - An error indicating what went wrong during validation, loading,
///   or cache operations. If an error occurs after cache initialization, an attempt is made
///   to abort the transaction.
///
/// # Errors
///
/// Returns `SnvLoadError` if:
/// - The requesting user does not match the authenticated user
/// - The patient ID list is empty or contains duplicates
/// - The data source fails to load data
/// - Analysis selections don't match the ticket's patient list
/// - Cache operations fail
/// - Raw data is missing or invalid
/// - Model validation fails
use crate::{
    Application::cache::{ SnvCacheError, SnvCacheStore },
    Application::snvloader::normalize_snv_payload,
    Domain::{ SnvDataset, SnvRawData },
};
use crate::Entities::SnvLoad::{
    LoadSnvDataRequest,
    SnvLoadCommand,
    SnvLoadResponse,
    SnvLoadStatus,
    SnvLoadTicket,
    SnvLoadWarning,
    SnvLoadWarningCode,
};
use serde_json::Value;
use std::{ collections::{ BTreeSet, HashSet }, time::Instant };
use uuid::Uuid;

pub trait SnvLoadSource: Send + Sync {
    fn load(&self, user_id: &str, patient_ids: &[Uuid]) -> Result<String, String>;
}

#[derive(Debug)]
pub enum SnvLoadError {
    OwnerMismatch,
    EmptyPatientList,
    DuplicatePatientIds,
    Source(String),
    Abort {
        cause: String,
        abort: SnvCacheError,
    },
    SelectionMismatch,
    MissingRawData,
    InvalidRawData(serde_json::Error),
    InvalidModel(crate::Domain::SnvModelError),
    Cache(SnvCacheError),
}

impl std::fmt::Display for SnvLoadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OwnerMismatch =>
                formatter.write_str("SNV load session owner does not match authenticated user"),
            Self::EmptyPatientList => {
                formatter.write_str("SNV load requires at least one patient ID")
            }
            Self::DuplicatePatientIds => {
                formatter.write_str("SNV load contains duplicate patient IDs")
            }
            Self::Source(error) => formatter.write_str(error),
            Self::Abort { cause, abort } => {
                write!(formatter, "{cause}; SNV abort failed: {abort}")
            }
            Self::SelectionMismatch =>
                formatter.write_str(
                    "SNV analysis selections do not match the load ticket patients"
                ),
            Self::MissingRawData => formatter.write_str("successful SNV load has no raw data"),
            Self::InvalidRawData(error) => {
                write!(formatter, "invalid SNV raw-data transport: {error}")
            }
            Self::InvalidModel(error) => write!(formatter, "invalid SNV model: {error}"),
            Self::Cache(error) => write!(formatter, "SNV cache operation failed: {error}"),
        }
    }
}

impl std::error::Error for SnvLoadError {}

fn validate_request(
    request: &LoadSnvDataRequest,
    authenticated_user: &str
) -> Result<(), SnvLoadError> {
    if request.user_id != authenticated_user {
        return Err(SnvLoadError::OwnerMismatch);
    }
    if request.patient_ids.is_empty() {
        return Err(SnvLoadError::EmptyPatientList);
    }
    let unique: HashSet<_> = request.patient_ids.iter().collect();
    if unique.len() != request.patient_ids.len() {
        return Err(SnvLoadError::DuplicatePatientIds);
    }
    Ok(())
}

pub(crate) fn elapsed_millis(started: Instant) -> u64 {
    started
        .elapsed()
        .as_millis()
        .min(u64::MAX as u128) as u64
}

pub(crate) fn abort_with_error(
    cache: &dyn SnvCacheStore,
    ticket: &SnvLoadTicket,
    error: SnvLoadError
) -> SnvLoadError {
    match cache.abort_load(ticket) {
        Ok(()) => error,
        Err(abort) =>
            SnvLoadError::Abort {
                cause: error.to_string(),
                abort,
            },
    }
}

pub fn load_snvs_with(
    source: &dyn SnvLoadSource,
    cache: &dyn SnvCacheStore,
    request: &LoadSnvDataRequest,
    authenticated_user: &str
) -> Result<SnvLoadResponse, SnvLoadError> {
    validate_request(request, authenticated_user)?;

    let started = Instant::now();
    let ticket = cache
        .begin_load(&request.session_key, &request.user_id, request.patient_ids.clone())
        .map_err(SnvLoadError::Cache)?;

    let payload = match source.load(authenticated_user, &request.patient_ids) {
        Ok(result) => result,
        Err(source) => {
            return Err(abort_with_error(cache, &ticket, SnvLoadError::Source(source)));
        }
    };

    let read_result = normalize_snv_payload(&payload)
        .map_err(|error| abort_with_error(cache, &ticket, SnvLoadError::Source(error.to_string())))?;
    let command = SnvLoadCommand {
        ticket,
        raw_data: read_result.raw_data,
        selections: read_result.selections,
    };

    if command.selections.iter().any(|selection| selection.analysis_id.is_none()) {
        cache.abort_load(&command.ticket).map_err(SnvLoadError::Cache)?;
        let mut response = build_not_loaded_response(&command);
        response.duration_ms = elapsed_millis(started);
        return Ok(response);
    }

    let selected_patients: Vec<_> = command.selections
        .iter()
        .map(|selection| selection.patient_id)
        .collect();
    if selected_patients != command.ticket.patient_ids {
        return Err(abort_with_error(cache, &command.ticket, SnvLoadError::SelectionMismatch));
    }

    let ticket = command.ticket.clone();
    let mut response = publish_loaded(cache, command)
        .map_err(|error| abort_with_error(cache, &ticket, error))?;
    response.duration_ms = elapsed_millis(started);
    Ok(response)
}

pub fn selection_warnings(command: &SnvLoadCommand) -> Vec<SnvLoadWarning> {
    command.selections
        .iter()
        .filter_map(|selection| {
            selection.analysis_id.map(|analysis_id| SnvLoadWarning {
                code: SnvLoadWarningCode::TemporaryAnalysisAutoSelection,
                patient_id: selection.patient_id,
                analysis_id: Some(analysis_id),
                message: format!(
                    "Für Patient {} wurde vorübergehend automatisch analyses[0] mit der Analyse-ID {} ausgewählt, weil die UI noch keine Analyseauswahl übermittelt.",
                    selection.patient_id,
                    analysis_id
                ),
            })
        })
        .collect()
}

pub fn build_not_loaded_response(command: &SnvLoadCommand) -> SnvLoadResponse {
    let warnings = command.selections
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
    command: SnvLoadCommand
) -> Result<SnvLoadResponse, SnvLoadError> {
    let raw_value: Value = command.raw_data.clone().ok_or(SnvLoadError::MissingRawData)?;
    let raw_data: SnvRawData = serde_json
        ::from_value(raw_value)
        .map_err(SnvLoadError::InvalidRawData)?;
    let dataset = SnvDataset::try_from_raw_data(raw_data).map_err(SnvLoadError::InvalidModel)?;
    let footprint = dataset.serialized_footprint().map_err(SnvLoadError::InvalidRawData)?;
    let variant_count = dataset.raw_data.variants.len();
    let annotation_names: Vec<String> = dataset.raw_data.annotations
        .values()
        .map(|annotation| annotation.annotation_name.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let warnings = selection_warnings(&command);
    let entry = cache
        .publish(command.ticket.clone(), command.ticket.patient_ids.clone(), dataset)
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
