//! Lossless SNV data and derived lookup structures.

pub mod annotation;
pub mod raw_data;
pub mod variant_map;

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
