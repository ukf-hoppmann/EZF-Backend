//! Stable ID-based filter index derived from authoritative SNV records.

use crate::Domain::raw_data::{SnvModelError, SnvRawData};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use uuid::Uuid;

/// Variant ID to patient ID to concrete occurrence IDs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariantMap {
    pub by_variant: HashMap<Uuid, HashMap<Uuid, Vec<Uuid>>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerializedFootprint {
    pub raw_data_bytes: usize,
    pub variant_map_bytes: usize,
    pub combined_bytes: usize,
}

/// One consistent load generation containing source records and its derived index.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SnvDataset {
    pub raw_data: SnvRawData,
    pub variant_map: VariantMap,
}

impl SnvDataset {
    /// Validates the raw records and builds the ID-only filter index.
    pub fn try_from_raw_data(raw_data: SnvRawData) -> Result<Self, SnvModelError> {
        raw_data.validate()?;

        let mut patients_by_analysis: HashMap<Uuid, BTreeSet<Uuid>> = HashMap::new();
        for mapping in raw_data.seq_ana_maps.values() {
            let sequence = &raw_data.sequences[&mapping.sequence_id];
            let sample = &raw_data.samples[&sequence.sample_id];
            patients_by_analysis
                .entry(mapping.analysis_id)
                .or_default()
                .insert(sample.patient_id);
        }

        let mut variant_map = VariantMap::default();
        for occurrence in raw_data.analysis_specific_variants.values() {
            let patient_ids = patients_by_analysis.get(&occurrence.analysis_id).ok_or(
                SnvModelError::AnalysisWithoutPatient {
                    analysis_id: occurrence.analysis_id,
                },
            )?;
            for patient_id in patient_ids {
                variant_map
                    .by_variant
                    .entry(occurrence.variant_id)
                    .or_default()
                    .entry(*patient_id)
                    .or_default()
                    .push(occurrence.id);
            }
        }
        for patients in variant_map.by_variant.values_mut() {
            for occurrences in patients.values_mut() {
                occurrences.sort_unstable();
                occurrences.dedup();
            }
        }

        Ok(Self {
            raw_data,
            variant_map,
        })
    }

    /// Measures the serialized cache payload without estimating allocator overhead.
    pub fn serialized_footprint(&self) -> Result<SerializedFootprint, serde_json::Error> {
        let raw_data_bytes = serde_json::to_vec(&self.raw_data)?.len();
        let variant_map_bytes = serde_json::to_vec(&self.variant_map)?.len();
        let combined_bytes = serde_json::to_vec(self)?.len();
        Ok(SerializedFootprint {
            raw_data_bytes,
            variant_map_bytes,
            combined_bytes,
        })
    }
}
