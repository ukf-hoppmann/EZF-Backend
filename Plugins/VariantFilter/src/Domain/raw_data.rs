/// Represents raw genomic data for SNV (Single Nucleotide Variant) analysis.
///
/// This struct serves as a container for relational data organized in multiple hash maps,
/// each mapping unique identifiers to their corresponding records. It maintains referential
/// integrity between patients, samples, sequences, analyses, and variant information.
///
/// # Fields
///
/// * `patients` - Maps patient UUIDs to their demographic and medical records
/// * `samples` - Maps sample UUIDs to tissue sample information linked to patients
/// * `sequences` - Maps sequence UUIDs to sequencing data linked to samples
/// * `seq_ana_maps` - Maps composite keys to relationships between sequences and analyses
/// * `analyses` - Maps analysis UUIDs to variant analysis records and quality control data
/// * `variants` - Maps variant UUIDs to base variant records
/// * `simple_variants` - Maps simple variant UUIDs to detailed SNV information including alleles and positions
/// * `analysis_specific_variants` - Maps analysis-specific variant UUIDs to occurrences of variants in specific analyses
/// * `annotations` - Maps annotation UUIDs to metadata and interpretation data for variants
/// * `annotation_maps` - Maps composite keys to relationships between annotations and analysis-specific variants
///
/// # Validation
///
/// Use the [`validate`](Self::validate) method to ensure referential integrity across all tables.
/// This checks that all foreign key references point to existing records and that composite keys
/// match their record contents.
///
/// # Example
///
/// ```ignore
/// let raw_data = SnvRawData::default();
/// raw_data.validate().expect("Data integrity check failed");
/// let annotations = raw_data.annotations_for_occurrence(occurrence_id)?;
/// ```
use crate::Domain::annotation::{ AnnotationValuesByName, interpret_annotation };
use chrono::{ NaiveDate, NaiveDateTime };
use serde::{ Deserialize, Deserializer, Serialize, Serializer, de::Error as DeError };
use serde_json::Value;
use std::{ collections::HashMap, error::Error, fmt };
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PatientSex {
    #[serde(rename = "f")]
    Female,
    #[serde(rename = "m")]
    Male,
    #[serde(rename = "u")]
    Undefined,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Chromosome {
    #[serde(rename = "1")]
    One,
    #[serde(rename = "2")]
    Two,
    #[serde(rename = "3")]
    Three,
    #[serde(rename = "4")]
    Four,
    #[serde(rename = "5")]
    Five,
    #[serde(rename = "6")]
    Six,
    #[serde(rename = "7")]
    Seven,
    #[serde(rename = "8")]
    Eight,
    #[serde(rename = "9")]
    Nine,
    #[serde(rename = "10")]
    Ten,
    #[serde(rename = "11")]
    Eleven,
    #[serde(rename = "12")]
    Twelve,
    #[serde(rename = "13")]
    Thirteen,
    #[serde(rename = "14")]
    Fourteen,
    #[serde(rename = "15")]
    Fifteen,
    #[serde(rename = "16")]
    Sixteen,
    #[serde(rename = "17")]
    Seventeen,
    #[serde(rename = "18")]
    Eighteen,
    #[serde(rename = "19")]
    Nineteen,
    #[serde(rename = "20")]
    Twenty,
    #[serde(rename = "21")]
    TwentyOne,
    #[serde(rename = "22")]
    TwentyTwo,
    X,
    Y,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VariantType {
    Somatic,
    Germline,
    #[serde(rename = "tumor only")]
    TumorOnly,
    Loh,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatientRecord {
    pub id: Uuid,
    pub first_name: String,
    pub last_name: String,
    pub primary_hospital_id: String,
    pub date_of_birth: NaiveDate,
    pub sex: PatientSex,
    pub created_at: NaiveDateTime,
    pub changed_at: NaiveDateTime,
    pub created_by: Uuid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SampleRecord {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub tissue_type: String,
    pub tumor_cell_content: f64,
    pub sample_id: String,
    pub sample_type: String,
    pub created_by: Uuid,
    pub changed_at: NaiveDateTime,
    pub created_at: NaiveDateTime,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SequenceRecord {
    pub id: Uuid,
    pub sample_id: Uuid,
    pub file_id: Uuid,
    pub sequence_name: String,
    pub sequence_metadata: Value,
    pub created_at: NaiveDateTime,
    pub changed_at: NaiveDateTime,
    pub created_by: Uuid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalysisRecord {
    pub id: Uuid,
    pub reference_genome_id: Uuid,
    pub pipeline_id: Uuid,
    pub file_id: Uuid,
    pub date_of_report: NaiveDateTime,
    pub start_of_analysis: NaiveDateTime,
    pub qc: Value,
    pub changed_at: NaiveDateTime,
    pub created_at: NaiveDateTime,
    pub created_by: Uuid,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariantRecord {
    pub id: Uuid,
    pub changed_at: NaiveDateTime,
    pub created_at: NaiveDateTime,
    pub created_by: Uuid,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalysisSpecificVariantRecord {
    pub id: Uuid,
    pub variant_id: Uuid,
    pub tool_id: Uuid,
    pub analysis_id: Uuid,
    pub changed_at: NaiveDateTime,
    pub created_at: NaiveDateTime,
    pub created_by: Uuid,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimpleVariantRecord {
    pub id: Uuid,
    pub variant_id: Uuid,
    pub reference_allele: String,
    pub alt_allele: String,
    pub variant_type: VariantType,
    pub reference_allele_hash: [u8; 32],
    pub alt_allele_hash: [u8; 32],
    pub chromosome: Chromosome,
    pub start_position: i64,
    pub end_position: i64,
    pub created_at: NaiveDateTime,
    pub changed_at: NaiveDateTime,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnnotationRecord {
    pub id: Uuid,
    pub annotation_name: String,
    pub annotation_value: String,
    pub changed_at: NaiveDateTime,
    pub created_at: NaiveDateTime,
    pub created_by: Uuid,
}

macro_rules! composite_key {
    ($name:ident, $first:ident, $second:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub struct $name {
            pub $first: Uuid,
            pub $second: Uuid,
        }

        impl Serialize for $name {
            fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
            where
                S: Serializer,
            {
                serializer.serialize_str(&format!("{}:{}", self.$first, self.$second))
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                let encoded = String::deserialize(deserializer)?;
                let (first, second) = encoded
                    .split_once(':')
                    .ok_or_else(|| D::Error::custom("composite UUID key must contain ':'"))?;
                Ok(Self {
                    $first: Uuid::parse_str(first).map_err(D::Error::custom)?,
                    $second: Uuid::parse_str(second).map_err(D::Error::custom)?,
                })
            }
        }
    };
}

composite_key!(SeqAnaMapKey, analysis_id, sequence_id);
composite_key!(AnnotationMapKey, annotation_id, analysis_specific_variant_id);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeqAnaMapRecord {
    pub analysis_id: Uuid,
    pub sequence_id: Uuid,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnnotationMapRecord {
    pub annotation_id: Uuid,
    pub analysis_specific_variant_id: Uuid,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SnvRawData {
    pub patients: HashMap<Uuid, PatientRecord>,
    pub samples: HashMap<Uuid, SampleRecord>,
    pub sequences: HashMap<Uuid, SequenceRecord>,
    pub seq_ana_maps: HashMap<SeqAnaMapKey, SeqAnaMapRecord>,
    pub analyses: HashMap<Uuid, AnalysisRecord>,
    pub variants: HashMap<Uuid, VariantRecord>,
    pub simple_variants: HashMap<Uuid, SimpleVariantRecord>,
    pub analysis_specific_variants: HashMap<Uuid, AnalysisSpecificVariantRecord>,
    pub annotations: HashMap<Uuid, AnnotationRecord>,
    pub annotation_maps: HashMap<AnnotationMapKey, AnnotationMapRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnvModelError {
    RecordKeyMismatch {
        table: &'static str,
        key: Uuid,
        record_id: Uuid,
    },
    CompositeKeyMismatch {
        table: &'static str,
        key: String,
        record_key: String,
    },
    MissingReference {
        relationship: &'static str,
        source_id: Uuid,
        target_id: Uuid,
    },
    OccurrenceNotFound {
        occurrence_id: Uuid,
    },
    InvalidSimpleVariantCount {
        variant_id: Uuid,
        count: usize,
    },
    AnalysisWithoutPatient {
        analysis_id: Uuid,
    },
}

impl fmt::Display for SnvModelError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RecordKeyMismatch { table, key, record_id } =>
                write!(formatter, "{table} map key {key} does not match record id {record_id}"),
            Self::CompositeKeyMismatch { table, key, record_key } =>
                write!(formatter, "{table} map key {key} does not match record key {record_key}"),
            Self::MissingReference { relationship, source_id, target_id } =>
                write!(
                    formatter,
                    "{relationship} from record {source_id} references missing record {target_id}"
                ),
            Self::OccurrenceNotFound { occurrence_id } => {
                write!(formatter, "analysis_specific_variants.id {occurrence_id} was not found")
            }
            Self::InvalidSimpleVariantCount { variant_id, count } =>
                write!(
                    formatter,
                    "variants.id {variant_id} requires exactly one simple_variants record, found {count}"
                ),
            Self::AnalysisWithoutPatient { analysis_id } =>
                write!(
                    formatter,
                    "analyses.id {analysis_id} cannot be resolved to a patient through seq_ana_maps, sequences, and samples"
                ),
        }
    }
}

impl Error for SnvModelError {}

impl SnvRawData {
    pub fn validate(&self) -> Result<(), SnvModelError> {
        macro_rules! validate_record_keys {
            ($records:expr, $table:literal) => {
                for (key, record) in $records {
                    if *key != record.id {
                        return Err(SnvModelError::RecordKeyMismatch {
                            table: $table,
                            key: *key,
                            record_id: record.id,
                        });
                    }
                }
            };
        }

        validate_record_keys!(&self.patients, "patients");
        validate_record_keys!(&self.samples, "samples");
        validate_record_keys!(&self.sequences, "sequences");
        validate_record_keys!(&self.analyses, "analyses");
        validate_record_keys!(&self.variants, "variants");
        validate_record_keys!(&self.simple_variants, "simple_variants");
        validate_record_keys!(&self.analysis_specific_variants, "analysis_specific_variants");
        validate_record_keys!(&self.annotations, "annotations");

        for sample in self.samples.values() {
            if !self.patients.contains_key(&sample.patient_id) {
                return Err(SnvModelError::MissingReference {
                    relationship: "samples.patient_id",
                    source_id: sample.id,
                    target_id: sample.patient_id,
                });
            }
        }

        for sequence in self.sequences.values() {
            if !self.samples.contains_key(&sequence.sample_id) {
                return Err(SnvModelError::MissingReference {
                    relationship: "sequences.sample_id",
                    source_id: sequence.id,
                    target_id: sequence.sample_id,
                });
            }
        }

        for (key, record) in &self.seq_ana_maps {
            let record_key = SeqAnaMapKey {
                analysis_id: record.analysis_id,
                sequence_id: record.sequence_id,
            };
            if *key != record_key {
                return Err(SnvModelError::CompositeKeyMismatch {
                    table: "seq_ana_maps",
                    key: format!("{}:{}", key.analysis_id, key.sequence_id),
                    record_key: format!("{}:{}", record.analysis_id, record.sequence_id),
                });
            }
            if !self.analyses.contains_key(&record.analysis_id) {
                return Err(SnvModelError::MissingReference {
                    relationship: "seq_ana_maps.analysis_id",
                    source_id: record.sequence_id,
                    target_id: record.analysis_id,
                });
            }
            if !self.sequences.contains_key(&record.sequence_id) {
                return Err(SnvModelError::MissingReference {
                    relationship: "seq_ana_maps.sequence_id",
                    source_id: record.analysis_id,
                    target_id: record.sequence_id,
                });
            }
        }

        for simple_variant in self.simple_variants.values() {
            if !self.variants.contains_key(&simple_variant.variant_id) {
                return Err(SnvModelError::MissingReference {
                    relationship: "simple_variants.variant_id",
                    source_id: simple_variant.id,
                    target_id: simple_variant.variant_id,
                });
            }
        }

        for occurrence in self.analysis_specific_variants.values() {
            if !self.variants.contains_key(&occurrence.variant_id) {
                return Err(SnvModelError::MissingReference {
                    relationship: "analysis_specific_variants.variant_id",
                    source_id: occurrence.id,
                    target_id: occurrence.variant_id,
                });
            }
            if !self.analyses.contains_key(&occurrence.analysis_id) {
                return Err(SnvModelError::MissingReference {
                    relationship: "analysis_specific_variants.analysis_id",
                    source_id: occurrence.id,
                    target_id: occurrence.analysis_id,
                });
            }

            let simple_variant_count = self.simple_variants
                .values()
                .filter(|simple_variant| simple_variant.variant_id == occurrence.variant_id)
                .count();
            if simple_variant_count != 1 {
                return Err(SnvModelError::InvalidSimpleVariantCount {
                    variant_id: occurrence.variant_id,
                    count: simple_variant_count,
                });
            }
        }

        for (key, record) in &self.annotation_maps {
            let record_key = AnnotationMapKey {
                annotation_id: record.annotation_id,
                analysis_specific_variant_id: record.analysis_specific_variant_id,
            };
            if *key != record_key {
                return Err(SnvModelError::CompositeKeyMismatch {
                    table: "annotation_maps",
                    key: format!("{}:{}", key.annotation_id, key.analysis_specific_variant_id),
                    record_key: format!(
                        "{}:{}",
                        record.annotation_id,
                        record.analysis_specific_variant_id
                    ),
                });
            }
            if !self.annotations.contains_key(&record.annotation_id) {
                return Err(SnvModelError::MissingReference {
                    relationship: "annotation_maps.annotation_id",
                    source_id: record.analysis_specific_variant_id,
                    target_id: record.annotation_id,
                });
            }
            if !self.analysis_specific_variants.contains_key(&record.analysis_specific_variant_id) {
                return Err(SnvModelError::MissingReference {
                    relationship: "annotation_maps.analysis_specific_variant_id",
                    source_id: record.annotation_id,
                    target_id: record.analysis_specific_variant_id,
                });
            }
        }

        Ok(())
    }

    pub fn annotations_for_occurrence(
        &self,
        occurrence_id: Uuid
    ) -> Result<AnnotationValuesByName, SnvModelError> {
        if !self.analysis_specific_variants.contains_key(&occurrence_id) {
            return Err(SnvModelError::OccurrenceNotFound { occurrence_id });
        }
        self.validate()?;

        let mut grouped = AnnotationValuesByName::new();
        for annotation_map in self.annotation_maps
            .values()
            .filter(|annotation_map| annotation_map.analysis_specific_variant_id == occurrence_id) {
            let annotation = &self.annotations[&annotation_map.annotation_id];
            grouped
                .entry(annotation.annotation_name.clone())
                .or_default()
                .push(
                    interpret_annotation(
                        annotation.id,
                        &annotation.annotation_name,
                        &annotation.annotation_value
                    )
                );
        }
        for values in grouped.values_mut() {
            values.sort_by_key(|value| value.annotation_id);
        }
        Ok(grouped)
    }

    /// Groups every annotation by occurrence in one pass, instead of calling
    /// [`Self::annotations_for_occurrence`] (which revalidates the whole dataset) once per
    /// occurrence. Used by the filter engine, which needs annotations for many occurrences at
    /// once and must avoid rescanning the cache per filter (see "Evaluation order" in
    /// `docs/guides/variant-filter-contract.md`). Callers are expected to have already
    /// validated the dataset once (e.g. via `SnvDataset::try_from_raw_data`).
    pub fn annotations_by_occurrence(&self) -> HashMap<Uuid, AnnotationValuesByName> {
        let mut grouped: HashMap<Uuid, AnnotationValuesByName> = HashMap::new();
        for annotation_map in self.annotation_maps.values() {
            let Some(annotation) = self.annotations.get(&annotation_map.annotation_id) else {
                continue;
            };
            grouped
                .entry(annotation_map.analysis_specific_variant_id)
                .or_default()
                .entry(annotation.annotation_name.clone())
                .or_default()
                .push(
                    interpret_annotation(
                        annotation.id,
                        &annotation.annotation_name,
                        &annotation.annotation_value
                    )
                );
        }
        for by_name in grouped.values_mut() {
            for values in by_name.values_mut() {
                values.sort_by_key(|value| value.annotation_id);
            }
        }
        grouped
    }
}
