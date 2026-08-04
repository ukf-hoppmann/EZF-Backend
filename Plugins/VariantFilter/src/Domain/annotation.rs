//! Dynamic annotation interpretation without loss of database values.

use serde::{ Deserialize, Serialize };
use std::collections::HashMap;
use uuid::Uuid;

/// Version of the explicitly known annotation-name mapping.
pub const ANNOTATION_TYPE_MAPPING_VERSION: u16 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnnotationKind {
    Zygosity,
    Integer,
    Boolean,
    String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Zygosity {
    Het,
    Hom,
    Loh,
    Unk,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum TypedAnnotationValue {
    Zygosity(Zygosity),
    Integer(i64),
    Boolean(bool),
    String(String),
}

/// A typed view that always retains the exact database string.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnnotationValue {
    pub annotation_id: Uuid,
    pub raw_value: String,
    pub kind: AnnotationKind,
    pub interpreted_value: Option<TypedAnnotationValue>,
}

pub type AnnotationValuesByName = HashMap<String, Vec<AnnotationValue>>;

/// Returns the versioned interpretation kind for an annotation name.
pub fn annotation_kind(name: &str) -> AnnotationKind {
    match name {
        "zygosity" => AnnotationKind::Zygosity,
        "t_ref_count" | "t_alt_count" | "n_ref_count" | "n_alt_count" => AnnotationKind::Integer,
        "is_tumorsuppressor" | "is_oncogene" | "is_hotspot" | "is_flag" | "is_gene_positive_list" =>
            AnnotationKind::Boolean,
        _ => AnnotationKind::String,
    }
}

/// Interprets a database value while preserving its exact representation.
pub fn interpret_annotation(annotation_id: Uuid, name: &str, raw_value: &str) -> AnnotationValue {
    let kind = annotation_kind(name);
    let normalized = raw_value.trim();
    let interpreted_value = match kind {
        AnnotationKind::Zygosity =>
            match normalized.to_ascii_lowercase().as_str() {
                "het" => Some(TypedAnnotationValue::Zygosity(Zygosity::Het)),
                "hom" => Some(TypedAnnotationValue::Zygosity(Zygosity::Hom)),
                "loh" => Some(TypedAnnotationValue::Zygosity(Zygosity::Loh)),
                "unk" => Some(TypedAnnotationValue::Zygosity(Zygosity::Unk)),
                _ => None,
            }
        AnnotationKind::Integer => normalized.parse().ok().map(TypedAnnotationValue::Integer),
        AnnotationKind::Boolean =>
            match normalized.to_ascii_lowercase().as_str() {
                "true" | "1" => Some(TypedAnnotationValue::Boolean(true)),
                "false" | "0" => Some(TypedAnnotationValue::Boolean(false)),
                _ => None,
            }
        AnnotationKind::String => Some(TypedAnnotationValue::String(raw_value.to_owned())),
    };

    AnnotationValue {
        annotation_id,
        raw_value: raw_value.to_owned(),
        kind,
        interpreted_value,
    }
}
