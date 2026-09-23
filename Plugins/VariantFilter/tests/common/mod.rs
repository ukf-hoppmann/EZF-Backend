#![allow(dead_code)]

use VariantFilter::{
    Domain::{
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
        SnvRawData,
        VariantRecord,
        SnvDataset,
        VariantType,
    },
    Entities::SnvFilter::{
        ComplexFilterParameter,
        FilterSettings,
        ModeOfInheritance,
        SimpleFilterParameter,
    },
};
use chrono::NaiveDate;
use serde_json::json;
use uuid::Uuid;

/// Builds a minimal, referentially valid `SnvRawData` fixture, one patient/analysis at a
/// time. Each patient gets its own sample/sequence/analysis, so per-patient zygosity stays
/// independent (an analysis shared by several patients would attribute every one of its
/// occurrences to all of them, per `SnvDataset::try_from_raw_data`).
#[derive(Default)]
pub struct FixtureBuilder {
    raw: SnvRawData,
    next_id: u128,
}

pub fn timestamp() -> chrono::NaiveDateTime {
    chrono::NaiveDateTime::parse_from_str("2026-08-20 12:00:00", "%Y-%m-%d %H:%M:%S").unwrap()
}

impl FixtureBuilder {
    fn next(&mut self) -> Uuid {
        self.next_id += 1;
        Uuid::from_u128(self.next_id)
    }

    fn add_patient(&mut self) -> Uuid {
        let id = self.next();
        self.raw.patients.insert(id, PatientRecord {
            id,
            first_name: "Test".into(),
            last_name: "Patient".into(),
            primary_hospital_id: format!("H-{id}"),
            date_of_birth: NaiveDate::from_ymd_opt(1980, 1, 1).unwrap(),
            sex: PatientSex::Undefined,
            created_at: timestamp(),
            changed_at: timestamp(),
            created_by: id,
        });
        id
    }

    /// Adds a patient with its own sample/sequence/analysis and returns
    /// `(patient_id, analysis_id)`.
    pub fn add_patient_with_analysis(&mut self) -> (Uuid, Uuid) {
        let patient_id = self.add_patient();
        let sample_id = self.next();
        self.raw.samples.insert(sample_id, SampleRecord {
            id: sample_id,
            patient_id,
            tissue_type: "tumor".into(),
            tumor_cell_content: 0.5,
            sample_id: format!("sample-{sample_id}"),
            sample_type: "DNA".into(),
            created_by: patient_id,
            changed_at: timestamp(),
            created_at: timestamp(),
        });
        let sequence_id = self.next();
        let sequence_file_id = self.next();
        self.raw.sequences.insert(sequence_id, SequenceRecord {
            id: sequence_id,
            sample_id,
            file_id: sequence_file_id,
            sequence_name: format!("sequence-{sequence_id}"),
            sequence_metadata: json!({}),
            created_at: timestamp(),
            changed_at: timestamp(),
            created_by: patient_id,
        });
        let analysis_id = self.next();
        let reference_genome_id = self.next();
        let pipeline_id = self.next();
        let analysis_file_id = self.next();
        self.raw.analyses.insert(analysis_id, AnalysisRecord {
            id: analysis_id,
            reference_genome_id,
            pipeline_id,
            file_id: analysis_file_id,
            date_of_report: timestamp(),
            start_of_analysis: timestamp(),
            qc: json!({}),
            changed_at: timestamp(),
            created_at: timestamp(),
            created_by: patient_id,
        });
        let key = SeqAnaMapKey { analysis_id, sequence_id };
        self.raw.seq_ana_maps.insert(key, SeqAnaMapRecord { analysis_id, sequence_id });
        (patient_id, analysis_id)
    }

    pub fn add_variant(
        &mut self,
        chromosome: Chromosome,
        position: i64,
        reference: &str,
        alt: &str
    ) -> Uuid {
        let variant_id = self.next();
        self.raw.variants.insert(variant_id, VariantRecord {
            id: variant_id,
            changed_at: timestamp(),
            created_at: timestamp(),
            created_by: variant_id,
        });
        let simple_variant_id = self.next();
        self.raw.simple_variants.insert(simple_variant_id, SimpleVariantRecord {
            id: simple_variant_id,
            variant_id,
            reference_allele: reference.into(),
            alt_allele: alt.into(),
            variant_type: VariantType::Germline,
            reference_allele_hash: [0; 32],
            alt_allele_hash: [0; 32],
            chromosome,
            start_position: position,
            end_position: position,
            created_at: timestamp(),
            changed_at: timestamp(),
        });
        variant_id
    }

    /// Adds an occurrence of `variant_id` under `analysis_id`, with a `zygosity` annotation
    /// and any extra `(name, value)` annotations. Returns the occurrence id.
    pub fn add_occurrence(
        &mut self,
        variant_id: Uuid,
        analysis_id: Uuid,
        zygosity: &str,
        extra_annotations: &[(&str, &str)]
    ) -> Uuid {
        let occurrence_id = self.next();
        let tool_id = self.next();
        self.raw.analysis_specific_variants.insert(
            occurrence_id,
            AnalysisSpecificVariantRecord {
                id: occurrence_id,
                variant_id,
                tool_id,
                analysis_id,
                changed_at: timestamp(),
                created_at: timestamp(),
                created_by: occurrence_id,
            }
        );
        self.add_annotation(occurrence_id, "zygosity", zygosity);
        for (name, value) in extra_annotations {
            self.add_annotation(occurrence_id, name, value);
        }
        occurrence_id
    }

    pub fn add_annotation(&mut self, occurrence_id: Uuid, name: &str, value: &str) {
        let annotation_id = self.next();
        self.raw.annotations.insert(annotation_id, AnnotationRecord {
            id: annotation_id,
            annotation_name: name.into(),
            annotation_value: value.into(),
            changed_at: timestamp(),
            created_at: timestamp(),
            created_by: annotation_id,
        });
        let key = AnnotationMapKey {
            annotation_id,
            analysis_specific_variant_id: occurrence_id,
        };
        self.raw.annotation_maps.insert(key, AnnotationMapRecord {
            annotation_id,
            analysis_specific_variant_id: occurrence_id,
        });
    }

    pub fn build(self) -> SnvDataset {
        SnvDataset::try_from_raw_data(self.raw).expect("fixture must be a valid dataset")
    }
}

pub fn minimal_settings(index_uuid: Uuid) -> FilterSettings {
    FilterSettings {
        index_uuid,
        simple_filter_parameter: SimpleFilterParameter {
            is_cnv_change_filter: false,
            min_cnv_gain: None,
            min_cnv_loss: None,
            is_panel_filter: false,
            panel_gene_set: vec![],
            is_lookup_filter: false,
            lookup_gene_set: vec![],
            is_read_depth_filter: false,
            min_read_depth: None,
            is_gnomad_filter: false,
            max_frequency: None,
            is_impact_filter: false,
            impact_set: vec![],
        },
        complex_filter_parameter: ComplexFilterParameter {
            paternal_uuid: None,
            maternal_uuid: None,
            mode_of_inheritance: ModeOfInheritance::Dom,
            check_for_denovo: false,
            paternal_disease_known: false,
            maternal_disease_known: false,
            stringent: false,
            include_cnvs: false,
        },
        custom_filters: vec![],
    }
}
