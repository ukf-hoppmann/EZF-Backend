//! Read-only extraction of one multi-patient SNV transport payload.

#[cfg(not(test))]
use Common::Database::{MsSqlWorker::fetchDataAsync, Odbc::OdbcSupportedType};
#[cfg(not(test))]
use Entities::Data::SnvLoad::{AnalysisSelection, SnvLoadReadResult};
#[cfg(not(test))]
use odbc::safe::AutocommitMode;
use serde_json::{Map, Value};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fmt,
};
use uuid::Uuid;
#[cfg(not(test))]
use welds::{Client, WeldsError, WeldsModel};

#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct AnalysisSelection {
    pub patient_id: Uuid,
    pub analysis_id: Option<Uuid>,
}

#[cfg(test)]
#[derive(Debug, Clone, PartialEq)]
pub struct SnvLoadReadResult {
    pub raw_data: Option<Value>,
    pub selections: Vec<AnalysisSelection>,
}

/// Parameterized statement for the first SNV load.
///
/// Patient IDs are passed as JSON through `@p1`. The selected analysis is the
/// first ID in the technical `ORDER BY a.id`, not a clinical ranking.
pub const SNV_LOAD_SQL: &str = r#"
DECLARE @requested TABLE (ordinal int NOT NULL, patient_id uniqueidentifier NOT NULL);
INSERT INTO @requested (ordinal, patient_id)
SELECT CONVERT(int, [key]), TRY_CONVERT(uniqueidentifier, value)
FROM OPENJSON(@p1)
WHERE TRY_CONVERT(uniqueidentifier, value) IS NOT NULL;

DECLARE @selected TABLE (
    ordinal int NOT NULL,
    patient_id uniqueidentifier NOT NULL,
    analysis_id uniqueidentifier NULL
);
INSERT INTO @selected (ordinal, patient_id, analysis_id)
SELECT requested.ordinal, requested.patient_id, (
    SELECT TOP (1) a.id
    FROM samples s
    INNER JOIN sequences seq ON seq.sample_id = s.id
    INNER JOIN seq_ana_maps sam ON sam.sequence_id = seq.id
    INNER JOIN analyses a ON a.id = sam.analysis_id
    WHERE s.patient_id = requested.patient_id
    ORDER BY a.id
)
FROM @requested requested;

SELECT (
SELECT
JSON_QUERY(COALESCE((
    SELECT patient_id, analysis_id FROM @selected ORDER BY ordinal FOR JSON PATH
), '[]')) AS selections,
JSON_QUERY(COALESCE((
    SELECT DISTINCT p.id, p.first_name, p.last_name, p.primary_hospital_id,
        p.date_of_birth, p.sex, p.created_at, p.changed_at, p.created_by
    FROM patients p
    INNER JOIN @selected selected ON selected.patient_id = p.id
    WHERE selected.analysis_id IS NOT NULL
    FOR JSON PATH
), '[]')) AS patients,
JSON_QUERY(COALESCE((
    SELECT DISTINCT s.id, s.patient_id, s.tissue_type, s.tumor_cell_content,
        s.sample_id, s.sample_type, s.created_by, s.changed_at, s.created_at
    FROM samples s
    INNER JOIN sequences seq ON seq.sample_id = s.id
    INNER JOIN seq_ana_maps sam ON sam.sequence_id = seq.id
    INNER JOIN @selected selected
        ON selected.patient_id = s.patient_id AND selected.analysis_id = sam.analysis_id
    FOR JSON PATH
), '[]')) AS samples,
JSON_QUERY(COALESCE((
    SELECT DISTINCT seq.id, seq.sample_id, seq.file_id, seq.sequence_name,
        JSON_QUERY(CASE WHEN ISJSON(seq.sequence_metadata) = 1
            THEN seq.sequence_metadata ELSE '{}' END) AS sequence_metadata,
        seq.created_at, seq.changed_at, seq.created_by
    FROM sequences seq
    INNER JOIN samples s ON s.id = seq.sample_id
    INNER JOIN seq_ana_maps sam ON sam.sequence_id = seq.id
    INNER JOIN @selected selected
        ON selected.patient_id = s.patient_id AND selected.analysis_id = sam.analysis_id
    FOR JSON PATH
), '[]')) AS sequences,
JSON_QUERY(COALESCE((
    SELECT DISTINCT sam.analysis_id, sam.sequence_id
    FROM seq_ana_maps sam
    INNER JOIN sequences seq ON seq.id = sam.sequence_id
    INNER JOIN samples s ON s.id = seq.sample_id
    INNER JOIN @selected selected
        ON selected.patient_id = s.patient_id AND selected.analysis_id = sam.analysis_id
    FOR JSON PATH
), '[]')) AS seq_ana_maps,
JSON_QUERY(COALESCE((
    SELECT DISTINCT a.id, a.reference_genome_id, a.pipeline_id, a.file_id,
        a.date_of_report, a.start_of_analysis,
        JSON_QUERY(CASE WHEN ISJSON(a.qc) = 1 THEN a.qc ELSE '{}' END) AS qc,
        a.changed_at, a.created_at, a.created_by
    FROM analyses a
    INNER JOIN @selected selected ON selected.analysis_id = a.id
    FOR JSON PATH
), '[]')) AS analyses,
JSON_QUERY(COALESCE((
    SELECT DISTINCT v.id, v.changed_at, v.created_at, v.created_by
    FROM variants v
    INNER JOIN simple_variants sv ON sv.variant_id = v.id
    INNER JOIN analysis_specific_variants asv ON asv.variant_id = v.id
    INNER JOIN @selected selected ON selected.analysis_id = asv.analysis_id
    FOR JSON PATH
), '[]')) AS variants,
JSON_QUERY(COALESCE((
    SELECT DISTINCT sv.id, sv.variant_id, sv.reference_allele, sv.alt_allele,
        sv.variant_type,
        CONVERT(varchar(64), sv.reference_allele_hash, 2) AS reference_allele_hash,
        CONVERT(varchar(64), sv.alt_allele_hash, 2) AS alt_allele_hash,
        sv.chromosome, sv.start_position, sv.end_position, sv.created_at, sv.changed_at
    FROM simple_variants sv
    INNER JOIN analysis_specific_variants asv ON asv.variant_id = sv.variant_id
    INNER JOIN @selected selected ON selected.analysis_id = asv.analysis_id
    FOR JSON PATH
), '[]')) AS simple_variants,
JSON_QUERY(COALESCE((
    SELECT DISTINCT asv.id, asv.variant_id, asv.tool_id, asv.analysis_id,
        asv.changed_at, asv.created_at, asv.created_by
    FROM analysis_specific_variants asv
    INNER JOIN simple_variants sv ON sv.variant_id = asv.variant_id
    INNER JOIN @selected selected ON selected.analysis_id = asv.analysis_id
    FOR JSON PATH
), '[]')) AS analysis_specific_variants,
JSON_QUERY(COALESCE((
    SELECT DISTINCT ann.id, ann.annotation_name, ann.annotation_value,
        ann.changed_at, ann.created_at, ann.created_by
    FROM annotations ann
    INNER JOIN annotation_maps am ON am.annotation_id = ann.id
    INNER JOIN analysis_specific_variants asv ON asv.id = am.analysis_specific_variant_id
    INNER JOIN simple_variants sv ON sv.variant_id = asv.variant_id
    INNER JOIN @selected selected ON selected.analysis_id = asv.analysis_id
    FOR JSON PATH
), '[]')) AS annotations,
JSON_QUERY(COALESCE((
    SELECT DISTINCT am.annotation_id, am.analysis_specific_variant_id
    FROM annotation_maps am
    INNER JOIN analysis_specific_variants asv ON asv.id = am.analysis_specific_variant_id
    INNER JOIN simple_variants sv ON sv.variant_id = asv.variant_id
    INNER JOIN @selected selected ON selected.analysis_id = asv.analysis_id
    FOR JSON PATH
), '[]')) AS annotation_maps
FOR JSON PATH, WITHOUT_ARRAY_WRAPPER
) AS payload;
"#;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnvLoadReadError {
    DuplicatePatient(Uuid),
    MissingResolution(Uuid),
    InvalidPayload(String),
}

impl fmt::Display for SnvLoadReadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicatePatient(patient_id) => write!(formatter, "duplicate patient ID {patient_id}"),
            Self::MissingResolution(patient_id) => {
                write!(formatter, "database returned no resolution for patient {patient_id}")
            }
            Self::InvalidPayload(message) => formatter.write_str(message),
        }
    }
}

impl Error for SnvLoadReadError {}

#[cfg(not(test))]
#[derive(Default, Debug, Clone, WeldsModel)]
#[welds(table = "snvLoadJson")]
struct SnvLoadJsonRow {
    #[welds(primary_key)]
    payload: String,
}

#[cfg(not(test))]
impl OdbcSupportedType for SnvLoadJsonRow {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16,
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut row = Self::default();
        for column in 1..=cols {
            match column {
                1 => row.payload = cursor.get_data::<String>(column as u16)?.unwrap_or_default(),
                _ => unreachable!(),
            }
        }
        Ok(row)
    }
}

pub fn resolve_analysis_selections(
    patient_ids: &[Uuid],
    analyses_by_patient: &[(Uuid, Vec<Uuid>)],
) -> Result<Vec<AnalysisSelection>, SnvLoadReadError> {
    let mut seen = HashSet::new();
    for patient_id in patient_ids {
        if !seen.insert(*patient_id) {
            return Err(SnvLoadReadError::DuplicatePatient(*patient_id));
        }
    }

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
        return Err(SnvLoadReadError::InvalidPayload(
            "variant hash has an odd number of hexadecimal characters".into(),
        ));
    }
    let mut bytes = Vec::with_capacity(value.len() / 2);
    for offset in (0..value.len()).step_by(2) {
        let byte = u8::from_str_radix(&value[offset..offset + 2], 16).map_err(|error| {
            SnvLoadReadError::InvalidPayload(format!("variant hash is not hexadecimal: {error}"))
        })?;
        bytes.push(Value::from(byte));
    }
    if bytes.len() > 32 {
        return Err(SnvLoadReadError::InvalidPayload(
            "variant hash exceeds 32 bytes".into(),
        ));
    }
    bytes.resize(32, Value::from(0));
    Ok(Value::Array(bytes))
}

fn records_by_key(
    root: &mut Map<String, Value>,
    field: &str,
    key: impl Fn(&Map<String, Value>) -> Result<String, SnvLoadReadError>,
) -> Result<Value, SnvLoadReadError> {
    let records = root
        .remove(field)
        .unwrap_or_else(|| Value::Array(Vec::new()))
        .as_array()
        .cloned()
        .ok_or_else(|| SnvLoadReadError::InvalidPayload(format!("{field} must be an array")))?;
    let mut mapped = Map::new();
    for record in records {
        let object = record.as_object().ok_or_else(|| {
            SnvLoadReadError::InvalidPayload(format!("{field} record must be an object"))
        })?;
        mapped.insert(key(object)?, record);
    }
    Ok(Value::Object(mapped))
}

pub fn normalize_snv_payload(payload: &str) -> Result<SnvLoadReadResult, SnvLoadReadError> {
    let mut root = serde_json::from_str::<Value>(payload)
        .map_err(|error| SnvLoadReadError::InvalidPayload(error.to_string()))?
        .as_object()
        .cloned()
        .ok_or_else(|| SnvLoadReadError::InvalidPayload("SNV payload must be an object".into()))?;
    let selections: Vec<AnalysisSelection> = serde_json::from_value(
        root.remove("selections").unwrap_or_else(|| Value::Array(Vec::new())),
    )
    .map_err(|error| SnvLoadReadError::InvalidPayload(error.to_string()))?;

    if selections.iter().any(|selection| selection.analysis_id.is_none()) {
        return Ok(SnvLoadReadResult {
            raw_data: None,
            selections,
        });
    }

    if let Some(simple_variants) = root.get_mut("simple_variants").and_then(Value::as_array_mut) {
        for record in simple_variants {
            let object = record.as_object_mut().ok_or_else(|| {
                SnvLoadReadError::InvalidPayload("simple_variants record must be an object".into())
            })?;
            for field in ["reference_allele_hash", "alt_allele_hash"] {
                let encoded = object
                    .get(field)
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        SnvLoadReadError::InvalidPayload(format!(
                            "simple_variants.{field} must be hexadecimal text"
                        ))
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
        })?,
    );
    normalized.insert(
        "annotation_maps".into(),
        records_by_key(&mut root, "annotation_maps", |record| {
            let annotation = record
                .get("annotation_id")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    SnvLoadReadError::InvalidPayload(
                        "annotation_maps.annotation_id is missing".into(),
                    )
                })?;
            let occurrence = record
                .get("analysis_specific_variant_id")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    SnvLoadReadError::InvalidPayload(
                        "annotation_maps.analysis_specific_variant_id is missing".into(),
                    )
                })?;
            Ok(format!("{annotation}:{occurrence}"))
        })?,
    );

    Ok(SnvLoadReadResult {
        raw_data: Some(Value::Object(normalized)),
        selections,
    })
}

#[cfg(not(test))]
pub async fn read_snv_load(
    patient_ids: &[Uuid],
    connector: &dyn Client,
) -> Result<SnvLoadReadResult, WeldsError> {
    let mut seen = HashSet::new();
    for patient_id in patient_ids {
        if !seen.insert(*patient_id) {
            return Err(WeldsError::MigrationError(
                SnvLoadReadError::DuplicatePatient(*patient_id).to_string(),
            ));
        }
    }
    let encoded = serde_json::to_string(patient_ids)
        .map_err(|error| WeldsError::MigrationError(error.to_string()))?;
    let rows = fetchDataAsync::<SnvLoadJsonRow>(SNV_LOAD_SQL, &[&encoded], connector).await?;
    let payload = rows
        .first()
        .map(|row| row.payload.as_str())
        .ok_or(WeldsError::RowNowFound)?;
    normalize_snv_payload(payload)
        .map_err(|error| WeldsError::MigrationError(error.to_string()))
}
