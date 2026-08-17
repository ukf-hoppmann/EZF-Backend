/// Module for handling annotation types and values in the variant filter domain.
///
/// This module defines the core data structures and utilities for working with annotations,
/// including different annotation kinds (Zygosity, Integer, Boolean, String) and their
/// interpreted values.
///
/// # Constants
///
/// - `ANNOTATION_TYPE_MAPPING_VERSION`: Version of the annotation type mapping (currently 1)
///
/// # Enums
///
/// - `AnnotationKind`: Represents the type category of an annotation
/// - `Zygosity`: Represents zygosity states (Het, Hom, Loh, Unk)
/// - `TypedAnnotationValue`: Tagged enum containing the interpreted value for an annotation
///
/// # Structs
///
/// - `AnnotationValue`: Complete annotation with ID, raw value, kind, and interpreted value
///
/// # Type Aliases
///
/// - `AnnotationValuesByName`: A map of annotation names to their values
///
/// # Functions
///
/// - `annotation_kind`: Determines the kind of annotation based on its name
/// - `interpret_annotation`: Parses and interprets a raw annotation value into its typed form
use serde::{ Deserialize, Serialize };
use std::collections::HashMap;
use uuid::Uuid;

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnnotationValue {
    pub annotation_id: Uuid,
    pub raw_value: String,
    pub kind: AnnotationKind,
    pub interpreted_value: Option<TypedAnnotationValue>,
}

pub type AnnotationValuesByName = HashMap<String, Vec<AnnotationValue>>;

pub fn annotation_kind(name: &str) -> AnnotationKind {
    match name {
        "zygosity" => AnnotationKind::Zygosity,
        "t_ref_count" | "t_alt_count" | "n_ref_count" | "n_alt_count" => AnnotationKind::Integer,
        "is_tumorsuppressor" | "is_oncogene" | "is_hotspot" | "is_flag" | "is_gene_positive_list" =>
            AnnotationKind::Boolean,
        _ => AnnotationKind::String,
    }
}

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
