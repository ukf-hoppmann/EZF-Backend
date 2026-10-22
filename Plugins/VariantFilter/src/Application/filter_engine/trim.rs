use crate::Domain::raw_data::{ SimpleVariantRecord, SnvRawData };
use std::collections::{ BTreeSet, HashMap };
use uuid::Uuid;

/// Trims `raw` to the given occurrences and every record they reference, keeping the result
/// referentially valid (`SnvRawData::validate` still succeeds on it).
pub(super) fn trim_to_occurrences(
    raw: &SnvRawData,
    kept_occurrence_ids: &BTreeSet<Uuid>
) -> SnvRawData {
    let mut result = SnvRawData::default();
    let simple_variant_by_variant_id: HashMap<Uuid, &SimpleVariantRecord> = raw.simple_variants
        .values()
        .map(|simple_variant| (simple_variant.variant_id, simple_variant))
        .collect();

    for occurrence_id in kept_occurrence_ids {
        let Some(occurrence) = raw.analysis_specific_variants.get(occurrence_id) else {
            continue;
        };
        result.analysis_specific_variants.insert(*occurrence_id, occurrence.clone());

        if let Some(variant) = raw.variants.get(&occurrence.variant_id) {
            result.variants.entry(occurrence.variant_id).or_insert_with(|| variant.clone());
        }
        if let Some(&simple_variant) = simple_variant_by_variant_id.get(&occurrence.variant_id) {
            result.simple_variants
                .entry(simple_variant.id)
                .or_insert_with(|| simple_variant.clone());
        }
        if let Some(analysis) = raw.analyses.get(&occurrence.analysis_id) {
            result.analyses.entry(occurrence.analysis_id).or_insert_with(|| analysis.clone());
        }
    }

    for (key, seq_ana_map) in &raw.seq_ana_maps {
        if !result.analyses.contains_key(&seq_ana_map.analysis_id) {
            continue;
        }
        result.seq_ana_maps.insert(*key, seq_ana_map.clone());
        if let Some(sequence) = raw.sequences.get(&seq_ana_map.sequence_id) {
            result.sequences.entry(sequence.id).or_insert_with(|| sequence.clone());
            if let Some(sample) = raw.samples.get(&sequence.sample_id) {
                result.samples.entry(sample.id).or_insert_with(|| sample.clone());
                if let Some(patient) = raw.patients.get(&sample.patient_id) {
                    result.patients.entry(patient.id).or_insert_with(|| patient.clone());
                }
            }
        }
    }

    for (key, annotation_map) in &raw.annotation_maps {
        if !kept_occurrence_ids.contains(&annotation_map.analysis_specific_variant_id) {
            continue;
        }
        result.annotation_maps.insert(*key, annotation_map.clone());
        if let Some(annotation) = raw.annotations.get(&annotation_map.annotation_id) {
            result.annotations.entry(annotation.id).or_insert_with(|| annotation.clone());
        }
    }

    result
}
