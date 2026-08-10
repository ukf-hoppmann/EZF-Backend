/// Reads and normalizes SNV (Single Nucleotide Variant) load data from the database.
///
/// This function retrieves SNV payload data from the database using the provided SQL expression
/// and patient IDs, then normalizes the JSON payload into a structured format.
///
/// # Arguments
///
/// * `sql_expression` - SQL query string to fetch SNV load data
/// * `patient_ids` - Slice of patient UUIDs to validate and process
/// * `connector` - Database client connection implementing the `Client` trait
///
/// # Returns
///
/// Returns `Result<SnvLoadReadResult, WeldsError>` containing:
/// - `Ok(SnvLoadReadResult)` with normalized SNV data and analysis selections on success
/// - `Err(WeldsError)` if database fetch fails, payload is missing, patient IDs are duplicated,
///   or payload normalization fails
///
/// # Errors
///
/// - `WeldsError::MigrationError` if patient IDs contain duplicates or JSON serialization fails
/// - `WeldsError::InsertFailed` if no payload is returned from the database query
/// - `WeldsError::MigrationError` if payload normalization encounters invalid data format
use Common::Database::MsSqlWorker::fetchDataAsync;
use Entities::Data::SnvLoad::{ AnalysisSelection, SnvLoadReadResult };
use serde_json::{ Map, Value };
use std::{ collections::{ HashMap, HashSet }, error::Error, fmt };
use uuid::Uuid;
use welds::{ Client, WeldsError };
use crate::InternalData::Scheme::GeneticModels::SnvLoadJsonRowResultData;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnvLoadReadError {
    DuplicatePatient(Uuid),
    MissingResolution(Uuid),
    InvalidPayload(String),
}

impl fmt::Display for SnvLoadReadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicatePatient(patient_id) =>
                write!(formatter, "duplicate patient ID {patient_id}"),
            Self::MissingResolution(patient_id) => {
                write!(formatter, "database returned no resolution for patient {patient_id}")
            }
            Self::InvalidPayload(message) => formatter.write_str(message),
        }
    }
}

impl Error for SnvLoadReadError {}

fn ensure_unique_patient_ids(patient_ids: &[Uuid]) -> Result<(), SnvLoadReadError> {
    let mut seen = HashSet::new();
    for patient_id in patient_ids {
        if !seen.insert(*patient_id) {
            return Err(SnvLoadReadError::DuplicatePatient(*patient_id));
        }
    }
    Ok(())
}

#[allow(dead_code)]
pub fn resolve_analysis_selections(
    patient_ids: &[Uuid],
    analyses_by_patient: &[(Uuid, Vec<Uuid>)]
) -> Result<Vec<AnalysisSelection>, SnvLoadReadError> {
    ensure_unique_patient_ids(patient_ids)?;

    let analyses: HashMap<Uuid, Vec<Uuid>> = analyses_by_patient.iter().cloned().collect();
    patient_ids
        .iter()
        .map(|patient_id| {
            let mut ids = analyses
                .get(patient_id)
                .cloned()
                .ok_or(SnvLoadReadError::MissingResolution(*patient_id))?;
            ids.sort_unstable();
            Ok(AnalysisSelection {
                patient_id: *patient_id,
                analysis_id: ids.into_iter().next(),
            })
        })
        .collect()
}

fn decode_hash(value: &str) -> Result<Value, SnvLoadReadError> {
    if value.len() % 2 != 0 {
        return Err(
            SnvLoadReadError::InvalidPayload(
                "variant hash has an odd number of hexadecimal characters".into()
            )
        );
    }
    let mut bytes = Vec::with_capacity(value.len() / 2);
    for offset in (0..value.len()).step_by(2) {
        let byte = u8
            ::from_str_radix(&value[offset..offset + 2], 16)
            .map_err(|error| {
                SnvLoadReadError::InvalidPayload(
                    format!("variant hash is not hexadecimal: {error}")
                )
            })?;
        bytes.push(Value::from(byte));
    }
    if bytes.len() > 32 {
        return Err(SnvLoadReadError::InvalidPayload("variant hash exceeds 32 bytes".into()));
    }
    bytes.resize(32, Value::from(0));
    Ok(Value::Array(bytes))
}

fn records_by_key(
    root: &mut Map<String, Value>,
    field: &str,
    key: impl Fn(&Map<String, Value>) -> Result<String, SnvLoadReadError>
) -> Result<Value, SnvLoadReadError> {
    let records = root
        .remove(field)
        .unwrap_or_else(|| Value::Array(Vec::new()))
        .as_array()
        .cloned()
        .ok_or_else(|| SnvLoadReadError::InvalidPayload(format!("{field} must be an array")))?;
    let mut mapped = Map::new();
    for record in records {
        let object = record
            .as_object()
            .ok_or_else(|| {
                SnvLoadReadError::InvalidPayload(format!("{field} record must be an object"))
            })?;
        mapped.insert(key(object)?, record);
    }
    Ok(Value::Object(mapped))
}

pub fn normalize_snv_payload(payload: &str) -> Result<SnvLoadReadResult, SnvLoadReadError> {
    let mut root = serde_json
        ::from_str::<Value>(payload)
        .map_err(|error| SnvLoadReadError::InvalidPayload(error.to_string()))?
        .as_object()
        .cloned()
        .ok_or_else(|| SnvLoadReadError::InvalidPayload("SNV payload must be an object".into()))?;
    let selections: Vec<AnalysisSelection> = serde_json
        ::from_value(root.remove("selections").unwrap_or_else(|| Value::Array(Vec::new())))
        .map_err(|error| SnvLoadReadError::InvalidPayload(error.to_string()))?;

    if selections.iter().any(|selection| selection.analysis_id.is_none()) {
        return Ok(SnvLoadReadResult {
            raw_data: None,
            selections,
        });
    }

    if let Some(simple_variants) = root.get_mut("simple_variants").and_then(Value::as_array_mut) {
        for record in simple_variants {
            let object = record
                .as_object_mut()
                .ok_or_else(|| {
                    SnvLoadReadError::InvalidPayload(
                        "simple_variants record must be an object".into()
                    )
                })?;
            for field in ["reference_allele_hash", "alt_allele_hash"] {
                let encoded = object
                    .get(field)
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        SnvLoadReadError::InvalidPayload(
                            format!("simple_variants.{field} must be hexadecimal text")
                        )
                    })?
                    .to_owned();
                object.insert(field.into(), decode_hash(&encoded)?);
            }
        }
    }

    let id_key = |record: &Map<String, Value>| {
        record
            .get("id")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| SnvLoadReadError::InvalidPayload("record ID is missing".into()))
    };
    let mut normalized = Map::new();
    for field in [
        "patients",
        "samples",
        "sequences",
        "analyses",
        "variants",
        "simple_variants",
        "analysis_specific_variants",
        "annotations",
    ] {
        normalized.insert(field.into(), records_by_key(&mut root, field, id_key)?);
    }
    normalized.insert(
        "seq_ana_maps".into(),
        records_by_key(&mut root, "seq_ana_maps", |record| {
            let analysis = record
                .get("analysis_id")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    SnvLoadReadError::InvalidPayload("seq_ana_maps.analysis_id is missing".into())
                })?;
            let sequence = record
                .get("sequence_id")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    SnvLoadReadError::InvalidPayload("seq_ana_maps.sequence_id is missing".into())
                })?;
            Ok(format!("{analysis}:{sequence}"))
        })?
    );
    normalized.insert(
        "annotation_maps".into(),
        records_by_key(&mut root, "annotation_maps", |record| {
            let annotation = record
                .get("annotation_id")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    SnvLoadReadError::InvalidPayload(
                        "annotation_maps.annotation_id is missing".into()
                    )
                })?;
            let occurrence = record
                .get("analysis_specific_variant_id")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    SnvLoadReadError::InvalidPayload(
                        "annotation_maps.analysis_specific_variant_id is missing".into()
                    )
                })?;
            Ok(format!("{annotation}:{occurrence}"))
        })?
    );

    Ok(SnvLoadReadResult {
        raw_data: Some(Value::Object(normalized)),
        selections,
    })
}

pub(crate) async fn read_snv_payload(
    sql_expression: &str,
    patient_ids: &[Uuid],
    connector: &dyn Client
) -> Result<SnvLoadReadResult, WeldsError> {
    ensure_unique_patient_ids(patient_ids).map_err(|error|
        WeldsError::MigrationError(error.to_string())
    )?;
    let encoded = serde_json
        ::to_string(patient_ids)
        .map_err(|error| WeldsError::MigrationError(error.to_string()))?;

    let rows = fetchDataAsync::<SnvLoadJsonRowResultData>(
        sql_expression,
        &[&encoded],
        connector
    ).await?;

    let payload = rows
        .first()
        .map(|row| row.payload.as_str())
        .ok_or(WeldsError::InsertFailed("Paylaod not detected".into()))?;
    normalize_snv_payload(payload).map_err(|error| WeldsError::MigrationError(error.to_string()))
}
