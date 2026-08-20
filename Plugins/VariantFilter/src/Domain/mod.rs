/// Domain module containing core data structures and domain logic for variant filtering.
///
/// This module provides three main sub-modules:
///
/// - [`annotation`]: Defines annotation types and utilities for interpreting variant annotations
/// - [`raw_data`]: Contains raw data structures for representing genetic records and analysis data
/// - [`variant_map`]: Provides variant mapping and dataset serialization functionality
///
/// # Exported Types
///
/// ## Annotation Types
/// - [`AnnotationKind`]: Enumeration of annotation categories
/// - [`AnnotationValue`]: Individual annotation values
/// - [`AnnotationValuesByName`]: Mapping of annotation names to their values
/// - [`TypedAnnotationValue`]: Annotation values with type information
/// - [`Zygosity`]: Genetic zygosity states
///
/// ## Raw Data Types
/// - [`AnalysisRecord`]: Represents a genetic analysis
/// - [`PatientRecord`]: Patient information record
/// - [`SampleRecord`]: Biological sample information
/// - [`SequenceRecord`]: Sequence analysis data
/// - [`VariantRecord`]: Genetic variant information
/// - [`SimpleVariantRecord`]: Simplified variant representation
/// - [`Chromosome`]: Chromosome identifiers
/// - [`PatientSex`]: Patient biological sex
/// - [`VariantType`]: Classification of genetic variants
/// - [`SnvRawData`]: Single nucleotide variant raw data container
/// - [`SnvModelError`]: Errors in SNV data modeling
/// - Various key and map record types for data association
///
/// ## Variant Map Types
/// - [`VariantMap`]: Maps variants for efficient querying
/// - [`SnvDataset`]: Dataset of SNV variants
/// - [`SerializedFootprint`]: Serialized variant footprint data
///
/// # Functions
/// - [`annotation_kind`]: Determines the kind of an annotation
/// - [`interpret_annotation`]: Interprets annotation values
pub mod annotation;
pub mod derived;
pub mod moi;
pub(crate) mod raw_data;
pub(crate) mod variant_map;

pub use annotation::{
    AnnotationKind,
    AnnotationValue,
    AnnotationValuesByName,
    TypedAnnotationValue,
    Zygosity,
    annotation_kind,
    interpret_annotation,
};
pub use raw_data::{
    AnalysisRecord,
    AnalysisSpecificVariantRecord,
    AnnotationMapKey,
    AnnotationMapRecord,
    AnnotationRecord,
    Chromosome,
    PatientRecord,
    PatientSex,
    SampleRecord,
    SeqAnaMapKey,
    SeqAnaMapRecord,
    SequenceRecord,
    SimpleVariantRecord,
    SnvModelError,
    SnvRawData,
    VariantRecord,
    VariantType,
};
pub use variant_map::{ SerializedFootprint, SnvDataset, VariantMap };
