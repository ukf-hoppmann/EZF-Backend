/// `FilterMain`: applies one `FilterSettings` evaluation to a cached, validated `SnvDataset`
/// without mutating it (`EZF-EFI-T-008`).
///
/// Like `Application/filter_settings.rs`, this operates directly on the `Entities` wire DTOs
/// (`ARCH-PLUG-005` forbids that in `Domain/`), while all inheritance/zygosity rules stay in
/// `Domain::moi` and derived-value resolution stays in `Domain::derived`.
///
/// # Pipeline (see "Evaluation order" in `docs/guides/variant-filter-contract.md`)
///
/// 1. Reject unsupported filter settings (active gnomAD filter without a loaded frequency
///    column; any CNV setting — no CNV data exists yet) and validate the rest of the contract
///    (`Application::filter_settings::validate_filter_settings`) against the columns actually
///    present in the loaded dataset.
/// 2. **Simple + Custom filters** (`simple`, `custom`) reduce the index patient's variants in
///    a single pass, using lookup structures built once (`SnvRawData::annotations_by_occurrence`,
///    a patient→SNV index) so no filter rescans the whole cache. Both build on the generic
///    value comparisons in `comparators`.
/// 3. **Complex filter (MOI)** (`complex`) evaluates the reduced set against `Domain::moi`,
///    treating parent variants purely as evidence (they never have to pass simple/custom
///    filters themselves).
/// 4. `trim` turns the surviving occurrence ids into a trimmed, still-referentially-valid
///    subset of the original `SnvRawData`.
pub mod comparators;
mod complex;
mod custom;
mod simple;
mod trim;

use crate::{
    Application::filter_settings::{ FilterSettingsError, validate_filter_settings },
    Domain::{
        moi::MoiOptions,
        raw_data::{ SimpleVariantRecord, SnvRawData },
        variant_map::SnvDataset,
    },
    Entities::SnvFilter::FilterSettings,
};
use std::collections::{ BTreeSet, HashMap };
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq)]
pub enum FilterEngineError {
    Settings(FilterSettingsError),
    /// `isGnomadFilter` is active, but no supported frequency column is loaded in this release.
    GnomadFilterUnavailable,
    /// A CNV setting (`isCnvChangeFilter` or `includeCnvs`) is active, but no CNV data exists.
    CnvFilterUnavailable,
    UnknownIndexPatient,
    UnknownParentPatient {
        role: &'static str,
    },
}

impl std::fmt::Display for FilterEngineError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Settings(error) => write!(formatter, "{error}"),
            Self::GnomadFilterUnavailable =>
                formatter.write_str(
                    "the gnomAD filter is active, but no supported frequency column is loaded yet"
                ),
            Self::CnvFilterUnavailable =>
                formatter.write_str(
                    "a CNV filter setting is active, but no CNV data is loaded yet"
                ),
            Self::UnknownIndexPatient =>
                formatter.write_str("the index patient is not part of the loaded SNV cache"),
            Self::UnknownParentPatient { role } =>
                write!(formatter, "the {role} patient is not part of the loaded SNV cache"),
        }
    }
}

impl std::error::Error for FilterEngineError {}

#[derive(Debug, Clone, PartialEq)]
pub struct FilterResult {
    /// The unfiltered variant shape (`SnvRawData`), trimmed to only the variants that survived
    /// filtering. Still referentially valid (`SnvRawData::validate` succeeds on it).
    pub raw_data: SnvRawData,
    pub kept_variant_count: usize,
}

/// Applies `settings` to `dataset` and returns the surviving subset. Never mutates `dataset`.
pub fn run_filter(
    dataset: &SnvDataset,
    settings: &FilterSettings
) -> Result<FilterResult, FilterEngineError> {
    if settings.simple_filter_parameter.is_gnomad_filter {
        return Err(FilterEngineError::GnomadFilterUnavailable);
    }
    if
        settings.simple_filter_parameter.is_cnv_change_filter ||
        settings.complex_filter_parameter.include_cnvs
    {
        return Err(FilterEngineError::CnvFilterUnavailable);
    }

    let known_columns = known_custom_filter_columns(&dataset.raw_data);
    validate_filter_settings(settings, &known_columns).map_err(FilterEngineError::Settings)?;

    if !dataset.raw_data.patients.contains_key(&settings.index_uuid) {
        return Err(FilterEngineError::UnknownIndexPatient);
    }
    if
        let Some(paternal) = settings.complex_filter_parameter.paternal_uuid &&
        !dataset.raw_data.patients.contains_key(&paternal)
    {
        return Err(FilterEngineError::UnknownParentPatient { role: "paternal" });
    }
    if
        let Some(maternal) = settings.complex_filter_parameter.maternal_uuid &&
        !dataset.raw_data.patients.contains_key(&maternal)
    {
        return Err(FilterEngineError::UnknownParentPatient { role: "maternal" });
    }

    let simple_variant_by_variant_id: HashMap<
        Uuid,
        &SimpleVariantRecord
    > = dataset.raw_data.simple_variants
        .values()
        .map(|simple_variant| (simple_variant.variant_id, simple_variant))
        .collect();
    let annotations_by_occurrence = dataset.raw_data.annotations_by_occurrence();
    let patient_snv_index = complex::build_patient_snv_index(
        &dataset.variant_map,
        &simple_variant_by_variant_id
    );

    let reduced_index_variants = simple::reduce_index_variants(
        dataset,
        &settings.index_uuid,
        &simple_variant_by_variant_id,
        &annotations_by_occurrence,
        &settings.simple_filter_parameter,
        &settings.custom_filters
    );

    let options = MoiOptions {
        check_for_denovo: settings.complex_filter_parameter.check_for_denovo,
        paternal_disease_known: settings.complex_filter_parameter.paternal_disease_known,
        maternal_disease_known: settings.complex_filter_parameter.maternal_disease_known,
    };

    let kept_occurrence_ids = complex::evaluate_complex_filter(
        &reduced_index_variants,
        &settings.complex_filter_parameter,
        &options,
        &annotations_by_occurrence,
        &patient_snv_index
    );

    let raw_data = trim::trim_to_occurrences(&dataset.raw_data, &kept_occurrence_ids);
    Ok(FilterResult {
        kept_variant_count: kept_occurrence_ids.len(),
        raw_data,
    })
}

fn known_custom_filter_columns(raw: &SnvRawData) -> BTreeSet<String> {
    raw.annotations
        .values()
        .map(|annotation| annotation.annotation_name.clone())
        .collect()
}
