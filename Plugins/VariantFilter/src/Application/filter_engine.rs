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
/// 2. **Simple + Custom filters** reduce the index patient's variants first, using lookup
///    structures built once (`SnvRawData::annotations_by_occurrence`, a patient→SNV index) so
///    no filter rescans the whole cache.
/// 3. **Complex filter (MOI)** evaluates the reduced set against `Domain::moi`, treating parent
///    variants purely as evidence (they never have to pass simple/custom filters themselves).
/// 4. The result is a trimmed, still-referentially-valid subset of the original `SnvRawData` —
///    the unfiltered variant *shape*, containing only the variants that survived.
use crate::{
    Application::filter_settings::{ FilterSettingsError, validate_filter_settings },
    Domain::{
        annotation::{ AnnotationValuesByName, TypedAnnotationValue, Zygosity },
        derived::{
            ImpactSeverity as DomainImpactSeverity,
            resolve_impact_severity,
            resolve_read_depth,
        },
        moi::{ self, FamilyEvidence, MoiOptions, SnvKey, ZygosityCall, classify_presence },
        raw_data::{ SimpleVariantRecord, SnvRawData },
        variant_map::{ SnvDataset, VariantMap },
    },
};
use crate::Entities::SnvFilter::{
    ComplexFilterParameter,
    CustomFilter,
    CustomFilterDataType,
    CustomFilterOperator,
    CustomFilterValue,
    FilterSettings,
    ImpactSeverity,
    ModeOfInheritance,
    SimpleFilterParameter,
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
    let patient_snv_index = build_patient_snv_index(
        &dataset.variant_map,
        &simple_variant_by_variant_id
    );

    let reduced_index_variants = reduce_index_variants(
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

    let kept_occurrence_ids = evaluate_complex_filter(
        &reduced_index_variants,
        &settings.complex_filter_parameter,
        &options,
        &annotations_by_occurrence,
        &patient_snv_index
    );

    let raw_data = trim_to_occurrences(&dataset.raw_data, &kept_occurrence_ids);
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

/// One index variant surviving simple+custom reduction, ready for MOI evaluation.
struct ReducedVariant {
    occurrence_id: Uuid,
    key: SnvKey,
    zygosity: ZygosityCall,
    genes: Vec<String>,
}

fn reduce_index_variants(
    dataset: &SnvDataset,
    index_uuid: &Uuid,
    simple_variant_by_variant_id: &HashMap<Uuid, &SimpleVariantRecord>,
    annotations_by_occurrence: &HashMap<Uuid, AnnotationValuesByName>,
    simple_params: &SimpleFilterParameter,
    custom_filters: &[CustomFilter]
) -> Vec<ReducedVariant> {
    let mut reduced = Vec::new();
    for (&variant_id, patients) in &dataset.variant_map.by_variant {
        let Some(occurrence_id) = patients
            .get(index_uuid)
            .and_then(|occurrences| occurrences.first()) else {
            continue;
        };
        let Some(&simple_variant) = simple_variant_by_variant_id.get(&variant_id) else {
            continue;
        };
        let empty = AnnotationValuesByName::new();
        let annotations = annotations_by_occurrence.get(occurrence_id).unwrap_or(&empty);

        if !passes_simple_filters(simple_variant, annotations, simple_params) {
            continue;
        }
        if !passes_custom_filters(annotations, custom_filters) {
            continue;
        }

        let zygosity = match extract_zygosity(annotations) {
            Some(zygosity) => classify_presence(Some(zygosity)),
            None => ZygosityCall::Indeterminate,
        };

        reduced.push(ReducedVariant {
            occurrence_id: *occurrence_id,
            key: SnvKey::from_variant(simple_variant),
            zygosity,
            genes: extract_genes(annotations),
        });
    }
    reduced
}

fn passes_simple_filters(
    _simple_variant: &SimpleVariantRecord,
    annotations: &AnnotationValuesByName,
    params: &SimpleFilterParameter
) -> bool {
    if
        params.is_panel_filter &&
        !gene_lists_intersect(&extract_genes(annotations), &params.panel_gene_set)
    {
        return false;
    }
    if
        params.is_lookup_filter &&
        !gene_lists_intersect(&extract_genes(annotations), &params.lookup_gene_set)
    {
        return false;
    }
    if params.is_read_depth_filter {
        if let Some(min_depth) = params.min_read_depth {
            let depth = resolve_read_depth(
                annotation_integer(annotations, "t_ref_count"),
                annotation_integer(annotations, "t_alt_count"),
                annotation_integer(annotations, "n_ref_count"),
                annotation_integer(annotations, "n_alt_count")
            );
            // Missing evidence must never exclude a variant: `depth == None` passes.
            if depth.is_some_and(|depth| depth < min_depth) {
                return false;
            }
        }
    }
    if params.is_impact_filter && !params.impact_set.is_empty() {
        match resolve_impact_severity(sequence_ontology_terms(annotations)) {
            Some(severity) => {
                if !params.impact_set.contains(&map_domain_severity(severity)) {
                    return false;
                }
            }
            None => {
                return false;
            }
        }
    }
    true
}

fn map_domain_severity(severity: DomainImpactSeverity) -> ImpactSeverity {
    match severity {
        DomainImpactSeverity::High => ImpactSeverity::High,
        DomainImpactSeverity::Med => ImpactSeverity::Med,
        DomainImpactSeverity::Low => ImpactSeverity::Low,
        DomainImpactSeverity::Modifier => ImpactSeverity::Modifier,
    }
}

fn gene_lists_intersect(a: &[String], b: &[String]) -> bool {
    a.iter().any(|left| b.iter().any(|right| left.eq_ignore_ascii_case(right)))
}

fn extract_genes(annotations: &AnnotationValuesByName) -> Vec<String> {
    annotations
        .get("hugo_symbol")
        .map(|values| {
            values
                .iter()
                .filter_map(|value| {
                    match &value.interpreted_value {
                        Some(TypedAnnotationValue::String(gene)) => Some(gene.clone()),
                        _ => None,
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

fn extract_zygosity(annotations: &AnnotationValuesByName) -> Option<Zygosity> {
    annotations
        .get("zygosity")?
        .first()
        .and_then(|value| {
            match value.interpreted_value {
                Some(TypedAnnotationValue::Zygosity(zygosity)) => Some(zygosity),
                _ => None,
            }
        })
}

fn annotation_integer(annotations: &AnnotationValuesByName, name: &str) -> Option<i64> {
    annotations
        .get(name)?
        .first()
        .and_then(|value| {
            match value.interpreted_value {
                Some(TypedAnnotationValue::Integer(number)) => Some(number),
                _ => None,
            }
        })
}

fn sequence_ontology_terms(annotations: &AnnotationValuesByName) -> impl Iterator<Item = &str> {
    annotations
        .get("sequence_ontology")
        .into_iter()
        .flatten()
        .filter_map(|value| {
            match &value.interpreted_value {
                Some(TypedAnnotationValue::String(term)) => Some(term.as_str()),
                _ => None,
            }
        })
}

// ---- Custom filter value comparison (`Application/filter_settings.rs` already validated
// operator/value-count/data-type consistency; this only evaluates the comparison itself) ----

fn passes_custom_filters(annotations: &AnnotationValuesByName, filters: &[CustomFilter]) -> bool {
    filters.iter().all(|filter| passes_custom_filter(annotations, filter))
}

fn passes_custom_filter(annotations: &AnnotationValuesByName, filter: &CustomFilter) -> bool {
    // Missing values do not satisfy a normal comparison (no `is_missing` operator yet).
    let Some(values) = annotations.get(&filter.filter_column) else {
        return false;
    };
    values.iter().any(|value| custom_filter_matches_raw_value(&value.raw_value, filter))
}

fn custom_filter_matches_raw_value(raw_value: &str, filter: &CustomFilter) -> bool {
    let trimmed = raw_value.trim();
    match filter.data_type {
        CustomFilterDataType::Integer => {
            let Ok(actual) = trimmed.parse::<i64>() else {
                return false;
            };
            match filter.operator {
                CustomFilterOperator::Equals => single_i64(filter) == Some(actual),
                CustomFilterOperator::In =>
                    filter.values.iter().any(|value| as_i64(value) == Some(actual)),
                CustomFilterOperator::GreaterThan =>
                    single_i64(filter).is_some_and(|bound| actual > bound),
                CustomFilterOperator::GreaterOrEqual =>
                    single_i64(filter).is_some_and(|bound| actual >= bound),
                CustomFilterOperator::LessThan =>
                    single_i64(filter).is_some_and(|bound| actual < bound),
                CustomFilterOperator::LessOrEqual =>
                    single_i64(filter).is_some_and(|bound| actual <= bound),
                CustomFilterOperator::Between => between_i64(filter, actual),
            }
        }
        CustomFilterDataType::Float => {
            let Ok(actual) = trimmed.parse::<f64>() else {
                return false;
            };
            match filter.operator {
                CustomFilterOperator::Equals => single_f64(filter) == Some(actual),
                CustomFilterOperator::In =>
                    filter.values.iter().any(|value| as_f64(value) == Some(actual)),
                CustomFilterOperator::GreaterThan =>
                    single_f64(filter).is_some_and(|bound| actual > bound),
                CustomFilterOperator::GreaterOrEqual =>
                    single_f64(filter).is_some_and(|bound| actual >= bound),
                CustomFilterOperator::LessThan =>
                    single_f64(filter).is_some_and(|bound| actual < bound),
                CustomFilterOperator::LessOrEqual =>
                    single_f64(filter).is_some_and(|bound| actual <= bound),
                CustomFilterOperator::Between => between_f64(filter, actual),
            }
        }
        CustomFilterDataType::Boolean => {
            let Some(actual) = parse_bool(trimmed) else {
                return false;
            };
            match filter.operator {
                CustomFilterOperator::Equals => single_bool(filter) == Some(actual),
                CustomFilterOperator::In =>
                    filter.values.iter().any(|value| as_bool(value) == Some(actual)),
                // Already rejected by `validate_filter_settings` for Boolean data types.
                _ => false,
            }
        }
        CustomFilterDataType::String => {
            match filter.operator {
                CustomFilterOperator::Equals =>
                    single_str(filter).is_some_and(|value| value.eq_ignore_ascii_case(trimmed)),
                CustomFilterOperator::In =>
                    filter.values
                        .iter()
                        .any(|value|
                            as_str(value).is_some_and(|value| value.eq_ignore_ascii_case(trimmed))
                        ),
                // Already rejected by `validate_filter_settings` for non-numeric data types.
                _ => false,
            }
        }
    }
}

fn as_i64(value: &CustomFilterValue) -> Option<i64> {
    match value {
        CustomFilterValue::Integer(number) => Some(*number),
        _ => None,
    }
}

fn as_f64(value: &CustomFilterValue) -> Option<f64> {
    match value {
        CustomFilterValue::Float(number) => Some(*number),
        CustomFilterValue::Integer(number) => Some(*number as f64),
        _ => None,
    }
}

fn as_bool(value: &CustomFilterValue) -> Option<bool> {
    match value {
        CustomFilterValue::Boolean(flag) => Some(*flag),
        _ => None,
    }
}

fn as_str(value: &CustomFilterValue) -> Option<&str> {
    match value {
        CustomFilterValue::String(text) => Some(text.as_str()),
        _ => None,
    }
}

fn single_i64(filter: &CustomFilter) -> Option<i64> {
    match filter.values.as_slice() {
        [value] => as_i64(value),
        _ => None,
    }
}

fn single_f64(filter: &CustomFilter) -> Option<f64> {
    match filter.values.as_slice() {
        [value] => as_f64(value),
        _ => None,
    }
}

fn single_bool(filter: &CustomFilter) -> Option<bool> {
    match filter.values.as_slice() {
        [value] => as_bool(value),
        _ => None,
    }
}

fn single_str(filter: &CustomFilter) -> Option<&str> {
    match filter.values.as_slice() {
        [value] => as_str(value),
        _ => None,
    }
}

fn between_i64(filter: &CustomFilter, actual: i64) -> bool {
    match filter.values.as_slice() {
        [lower, upper] =>
            match (as_i64(lower), as_i64(upper)) {
                (Some(lower), Some(upper)) => lower <= actual && actual <= upper,
                _ => false,
            }
        _ => false,
    }
}

fn between_f64(filter: &CustomFilter, actual: f64) -> bool {
    match filter.values.as_slice() {
        [lower, upper] =>
            match (as_f64(lower), as_f64(upper)) {
                (Some(lower), Some(upper)) => lower <= actual && actual <= upper,
                _ => false,
            }
        _ => false,
    }
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "true" | "1" => Some(true),
        "false" | "0" => Some(false),
        _ => None,
    }
}

// ---- Complex filter (MOI) ----

/// Applies the `stringent` gene-MOI gate to a DOM/REC candidate's own genes: without
/// `stringent`, always passes through `outcome.is_some()`. With `stringent`, every one of the
/// candidate's genes must have known gene-MOI evidence (`moi::gene_moi_status` != `NotKnown`);
/// a candidate with no gene annotation at all is rejected under `stringent` (nothing is known
/// about a gene that cannot even be named).
fn passes_gene_moi_gate(
    genes: &[String],
    outcome: Option<moi::MoiOutcome>,
    stringent: bool
) -> bool {
    if outcome.is_none() {
        return false;
    }
    if !stringent {
        return true;
    }
    !genes.is_empty() &&
        genes.iter().all(|gene| moi::apply_gene_moi_gate(outcome, gene, stringent).is_some())
}

/// `patient_id -> SnvKey -> representative occurrence_id`, built once so every candidate's
/// parent zygosity lookup is O(1) instead of rescanning the cache.
fn build_patient_snv_index(
    variant_map: &VariantMap,
    simple_variant_by_variant_id: &HashMap<Uuid, &SimpleVariantRecord>
) -> HashMap<Uuid, HashMap<SnvKey, Uuid>> {
    let mut index: HashMap<Uuid, HashMap<SnvKey, Uuid>> = HashMap::new();
    for (variant_id, patients) in &variant_map.by_variant {
        let Some(&simple_variant) = simple_variant_by_variant_id.get(variant_id) else {
            continue;
        };
        let key = SnvKey::from_variant(simple_variant);
        for (patient_id, occurrences) in patients {
            if let Some(&occurrence_id) = occurrences.first() {
                index.entry(*patient_id).or_default().insert(key.clone(), occurrence_id);
            }
        }
    }
    index
}

/// A patient with no matching occurrence is wild type per the contract ("the data model stores
/// variants, not wild types"). A matching occurrence whose zygosity cannot be read is
/// indeterminate, not wild type.
fn parent_zygosity_call(
    patient_snv_index: &HashMap<Uuid, HashMap<SnvKey, Uuid>>,
    annotations_by_occurrence: &HashMap<Uuid, AnnotationValuesByName>,
    parent_id: Uuid,
    key: &SnvKey
) -> ZygosityCall {
    let Some(&occurrence_id) = patient_snv_index
        .get(&parent_id)
        .and_then(|index| index.get(key)) else {
        return ZygosityCall::Wt;
    };
    match annotations_by_occurrence.get(&occurrence_id).and_then(extract_zygosity) {
        Some(zygosity) => classify_presence(Some(zygosity)),
        None => ZygosityCall::Indeterminate,
    }
}

#[allow(clippy::too_many_arguments)]
fn evaluate_complex_filter(
    reduced: &[ReducedVariant],
    complex_params: &ComplexFilterParameter,
    options: &MoiOptions,
    annotations_by_occurrence: &HashMap<Uuid, AnnotationValuesByName>,
    patient_snv_index: &HashMap<Uuid, HashMap<SnvKey, Uuid>>
) -> BTreeSet<Uuid> {
    let mut kept = BTreeSet::new();
    let father = complex_params.paternal_uuid;
    let mother = complex_params.maternal_uuid;

    let evaluate_evidence = |key: &SnvKey, index: ZygosityCall| FamilyEvidence {
        index,
        father: father.map(|parent_id|
            parent_zygosity_call(patient_snv_index, annotations_by_occurrence, parent_id, key)
        ),
        mother: mother.map(|parent_id|
            parent_zygosity_call(patient_snv_index, annotations_by_occurrence, parent_id, key)
        ),
    };

    match complex_params.mode_of_inheritance {
        ModeOfInheritance::Dom => {
            for candidate in reduced {
                let evidence = evaluate_evidence(&candidate.key, candidate.zygosity);
                let outcome = moi::dom_outcome(&evidence, options);
                if passes_gene_moi_gate(&candidate.genes, outcome, complex_params.stringent) {
                    kept.insert(candidate.occurrence_id);
                }
            }
        }
        ModeOfInheritance::Rec => {
            for candidate in reduced {
                let evidence = evaluate_evidence(&candidate.key, candidate.zygosity);
                let outcome = moi::rec_outcome(&evidence, options);
                if passes_gene_moi_gate(&candidate.genes, outcome, complex_params.stringent) {
                    kept.insert(candidate.occurrence_id);
                }
            }
        }
        ModeOfInheritance::CompHet => {
            let mut by_gene: HashMap<String, Vec<usize>> = HashMap::new();
            for (index, candidate) in reduced.iter().enumerate() {
                if candidate.zygosity != ZygosityCall::Het {
                    continue;
                }
                for gene in &candidate.genes {
                    by_gene.entry(gene.to_ascii_uppercase()).or_default().push(index);
                }
            }

            for (gene, indices) in &by_gene {
                let mut indices = indices.clone();
                indices.sort_unstable();
                indices.dedup();

                for i in 0..indices.len() {
                    for j in i + 1..indices.len() {
                        let a = &reduced[indices[i]];
                        let b = &reduced[indices[j]];
                        if a.key == b.key {
                            continue;
                        }

                        let outcome = match (father, mother) {
                            (None, None) => Some(moi::comp_het_index_only_outcome()),
                            (Some(parent_id), None) => {
                                let a_call = parent_zygosity_call(
                                    patient_snv_index,
                                    annotations_by_occurrence,
                                    parent_id,
                                    &a.key
                                );
                                let b_call = parent_zygosity_call(
                                    patient_snv_index,
                                    annotations_by_occurrence,
                                    parent_id,
                                    &b.key
                                );
                                moi::comp_het_duo_outcome(a_call, b_call, options)
                            }
                            (None, Some(parent_id)) => {
                                let a_call = parent_zygosity_call(
                                    patient_snv_index,
                                    annotations_by_occurrence,
                                    parent_id,
                                    &a.key
                                );
                                let b_call = parent_zygosity_call(
                                    patient_snv_index,
                                    annotations_by_occurrence,
                                    parent_id,
                                    &b.key
                                );
                                moi::comp_het_duo_outcome(a_call, b_call, options)
                            }
                            (Some(father_id), Some(mother_id)) => {
                                let component_a = (
                                    parent_zygosity_call(
                                        patient_snv_index,
                                        annotations_by_occurrence,
                                        father_id,
                                        &a.key
                                    ),
                                    parent_zygosity_call(
                                        patient_snv_index,
                                        annotations_by_occurrence,
                                        mother_id,
                                        &a.key
                                    ),
                                );
                                let component_b = (
                                    parent_zygosity_call(
                                        patient_snv_index,
                                        annotations_by_occurrence,
                                        father_id,
                                        &b.key
                                    ),
                                    parent_zygosity_call(
                                        patient_snv_index,
                                        annotations_by_occurrence,
                                        mother_id,
                                        &b.key
                                    ),
                                );
                                moi::comp_het_trio_outcome(
                                    component_a,
                                    component_b,
                                    options
                                ).filter(|_|
                                    moi::comp_het_disease_known_satisfied(
                                        component_a,
                                        component_b,
                                        options
                                    )
                                )
                            }
                        };

                        if
                            moi
                                ::apply_gene_moi_gate(outcome, gene, complex_params.stringent)
                                .is_some()
                        {
                            kept.insert(a.occurrence_id);
                            kept.insert(b.occurrence_id);
                        }
                    }
                }
            }
        }
    }

    kept
}

/// Trims `raw` to the given occurrences and every record they reference, keeping the result
/// referentially valid (`SnvRawData::validate` still succeeds on it).
fn trim_to_occurrences(raw: &SnvRawData, kept_occurrence_ids: &BTreeSet<Uuid>) -> SnvRawData {
    let mut result = SnvRawData::default();

    for occurrence_id in kept_occurrence_ids {
        let Some(occurrence) = raw.analysis_specific_variants.get(occurrence_id) else {
            continue;
        };
        result.analysis_specific_variants.insert(*occurrence_id, occurrence.clone());

        if let Some(variant) = raw.variants.get(&occurrence.variant_id) {
            result.variants.entry(occurrence.variant_id).or_insert_with(|| variant.clone());
        }
        if
            let Some(simple_variant) = raw.simple_variants
                .values()
                .find(|simple_variant| simple_variant.variant_id == occurrence.variant_id)
        {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Domain::raw_data::{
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
        VariantRecord,
        VariantType,
    };
    use chrono::NaiveDate;
    use serde_json::json;

    /// Builds a minimal, referentially valid `SnvRawData` fixture, one patient/analysis at a
    /// time. Each patient gets its own sample/sequence/analysis, so per-patient zygosity stays
    /// independent (an analysis shared by several patients would attribute every one of its
    /// occurrences to all of them, per `SnvDataset::try_from_raw_data`).
    #[derive(Default)]
    struct FixtureBuilder {
        raw: SnvRawData,
        next_id: u128,
    }

    fn timestamp() -> chrono::NaiveDateTime {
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
        fn add_patient_with_analysis(&mut self) -> (Uuid, Uuid) {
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

        fn add_variant(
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
        fn add_occurrence(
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

        fn add_annotation(&mut self, occurrence_id: Uuid, name: &str, value: &str) {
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

        fn build(self) -> SnvDataset {
            SnvDataset::try_from_raw_data(self.raw).expect("fixture must be a valid dataset")
        }
    }

    fn minimal_settings(index_uuid: Uuid) -> FilterSettings {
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

    #[test]
    fn dom_index_only_keeps_a_heterozygous_variant() {
        let mut builder = FixtureBuilder::default();
        let (index_id, index_analysis) = builder.add_patient_with_analysis();
        let variant_id = builder.add_variant(Chromosome::Seven, 100, "A", "G");
        let occurrence_id = builder.add_occurrence(
            variant_id,
            index_analysis,
            "het",
            &[("hugo_symbol", "BRCA1")]
        );
        let dataset = builder.build();

        let mut settings = minimal_settings(index_id);
        settings.complex_filter_parameter.mode_of_inheritance = ModeOfInheritance::Dom;

        let result = run_filter(&dataset, &settings).expect("filter should succeed");
        assert_eq!(result.kept_variant_count, 1);
        assert!(result.raw_data.analysis_specific_variants.contains_key(&occurrence_id));
        result.raw_data.validate().expect("trimmed result must stay referentially valid");
    }

    #[test]
    fn stringent_rejects_every_match_while_gene_moi_is_not_known() {
        let mut builder = FixtureBuilder::default();
        let (index_id, index_analysis) = builder.add_patient_with_analysis();
        let variant_id = builder.add_variant(Chromosome::Seven, 100, "A", "G");
        builder.add_occurrence(variant_id, index_analysis, "het", &[("hugo_symbol", "BRCA1")]);
        let dataset = builder.build();

        let mut settings = minimal_settings(index_id);
        settings.complex_filter_parameter.mode_of_inheritance = ModeOfInheritance::Dom;
        settings.complex_filter_parameter.stringent = true;

        let result = run_filter(&dataset, &settings).expect("filter should succeed");
        assert_eq!(result.kept_variant_count, 0);
    }

    #[test]
    fn stringent_rejects_a_gene_less_dom_candidate() {
        let mut builder = FixtureBuilder::default();
        let (index_id, index_analysis) = builder.add_patient_with_analysis();
        let variant_id = builder.add_variant(Chromosome::Seven, 100, "A", "G");
        // No hugo_symbol annotation at all.
        builder.add_occurrence(variant_id, index_analysis, "het", &[]);
        let dataset = builder.build();

        let mut settings = minimal_settings(index_id);
        settings.complex_filter_parameter.mode_of_inheritance = ModeOfInheritance::Dom;
        settings.complex_filter_parameter.stringent = true;

        let result = run_filter(&dataset, &settings).expect("filter should succeed");
        assert_eq!(result.kept_variant_count, 0);
    }

    #[test]
    fn dom_index_only_excludes_a_homozygous_variant() {
        let mut builder = FixtureBuilder::default();
        let (index_id, index_analysis) = builder.add_patient_with_analysis();
        let variant_id = builder.add_variant(Chromosome::Seven, 100, "A", "G");
        builder.add_occurrence(variant_id, index_analysis, "hom", &[]);
        let dataset = builder.build();

        let mut settings = minimal_settings(index_id);
        settings.complex_filter_parameter.mode_of_inheritance = ModeOfInheritance::Dom;

        let result = run_filter(&dataset, &settings).expect("filter should succeed");
        assert_eq!(result.kept_variant_count, 0);
    }

    #[test]
    fn panel_filter_excludes_a_variant_outside_the_selected_genes() {
        let mut builder = FixtureBuilder::default();
        let (index_id, index_analysis) = builder.add_patient_with_analysis();
        let variant_id = builder.add_variant(Chromosome::Seven, 100, "A", "G");
        builder.add_occurrence(variant_id, index_analysis, "het", &[("hugo_symbol", "TP53")]);
        let dataset = builder.build();

        let mut settings = minimal_settings(index_id);
        settings.simple_filter_parameter.is_panel_filter = true;
        settings.simple_filter_parameter.panel_gene_set = vec!["BRCA1".into()];

        let result = run_filter(&dataset, &settings).expect("filter should succeed");
        assert_eq!(result.kept_variant_count, 0);
    }

    #[test]
    fn dom_duo_keeps_a_variant_inherited_from_the_father() {
        let mut builder = FixtureBuilder::default();
        let (index_id, index_analysis) = builder.add_patient_with_analysis();
        let (father_id, father_analysis) = builder.add_patient_with_analysis();
        let variant_id = builder.add_variant(Chromosome::Seven, 100, "A", "G");
        builder.add_occurrence(variant_id, index_analysis, "het", &[]);
        builder.add_occurrence(variant_id, father_analysis, "het", &[]);
        let dataset = builder.build();

        let mut settings = minimal_settings(index_id);
        settings.complex_filter_parameter.mode_of_inheritance = ModeOfInheritance::Dom;
        settings.complex_filter_parameter.paternal_uuid = Some(father_id);

        let result = run_filter(&dataset, &settings).expect("filter should succeed");
        assert_eq!(result.kept_variant_count, 1);
    }

    #[test]
    fn dom_duo_excludes_a_de_novo_variant_when_flag_is_off() {
        let mut builder = FixtureBuilder::default();
        let (index_id, index_analysis) = builder.add_patient_with_analysis();
        let (father_id, _father_analysis) = builder.add_patient_with_analysis();
        let variant_id = builder.add_variant(Chromosome::Seven, 100, "A", "G");
        builder.add_occurrence(variant_id, index_analysis, "het", &[]);
        // Father has no occurrence of this variant at all -> wild type.
        let dataset = builder.build();

        let mut settings = minimal_settings(index_id);
        settings.complex_filter_parameter.mode_of_inheritance = ModeOfInheritance::Dom;
        settings.complex_filter_parameter.paternal_uuid = Some(father_id);
        settings.complex_filter_parameter.check_for_denovo = false;

        let result = run_filter(&dataset, &settings).expect("filter should succeed");
        assert_eq!(result.kept_variant_count, 0);

        settings.complex_filter_parameter.check_for_denovo = true;
        let result = run_filter(&dataset, &settings).expect("filter should succeed");
        assert_eq!(result.kept_variant_count, 1);
    }

    #[test]
    fn rec_trio_requires_both_parents_to_carry_the_variant() {
        let mut builder = FixtureBuilder::default();
        let (index_id, index_analysis) = builder.add_patient_with_analysis();
        let (father_id, father_analysis) = builder.add_patient_with_analysis();
        let (mother_id, mother_analysis) = builder.add_patient_with_analysis();
        let variant_id = builder.add_variant(Chromosome::Seven, 100, "A", "G");
        builder.add_occurrence(variant_id, index_analysis, "hom", &[]);
        builder.add_occurrence(variant_id, father_analysis, "het", &[]);
        builder.add_occurrence(variant_id, mother_analysis, "het", &[]);
        let dataset = builder.build();

        let mut settings = minimal_settings(index_id);
        settings.complex_filter_parameter.mode_of_inheritance = ModeOfInheritance::Rec;
        settings.complex_filter_parameter.paternal_uuid = Some(father_id);
        settings.complex_filter_parameter.maternal_uuid = Some(mother_id);

        let result = run_filter(&dataset, &settings).expect("filter should succeed");
        assert_eq!(result.kept_variant_count, 1);
    }

    #[test]
    fn comp_het_index_only_keeps_both_variants_of_a_matching_pair() {
        let mut builder = FixtureBuilder::default();
        let (index_id, index_analysis) = builder.add_patient_with_analysis();
        let variant_a = builder.add_variant(Chromosome::Seven, 100, "A", "G");
        let variant_b = builder.add_variant(Chromosome::Seven, 200, "C", "T");
        let occurrence_a = builder.add_occurrence(
            variant_a,
            index_analysis,
            "het",
            &[("hugo_symbol", "BRCA1")]
        );
        let occurrence_b = builder.add_occurrence(
            variant_b,
            index_analysis,
            "het",
            &[("hugo_symbol", "BRCA1")]
        );
        let dataset = builder.build();

        let mut settings = minimal_settings(index_id);
        settings.complex_filter_parameter.mode_of_inheritance = ModeOfInheritance::CompHet;

        let result = run_filter(&dataset, &settings).expect("filter should succeed");
        assert_eq!(result.kept_variant_count, 2);
        assert!(result.raw_data.analysis_specific_variants.contains_key(&occurrence_a));
        assert!(result.raw_data.analysis_specific_variants.contains_key(&occurrence_b));
    }

    #[test]
    fn comp_het_ignores_two_het_variants_in_different_genes() {
        let mut builder = FixtureBuilder::default();
        let (index_id, index_analysis) = builder.add_patient_with_analysis();
        let variant_a = builder.add_variant(Chromosome::Seven, 100, "A", "G");
        let variant_b = builder.add_variant(Chromosome::Seven, 200, "C", "T");
        builder.add_occurrence(variant_a, index_analysis, "het", &[("hugo_symbol", "BRCA1")]);
        builder.add_occurrence(variant_b, index_analysis, "het", &[("hugo_symbol", "TP53")]);
        let dataset = builder.build();

        let mut settings = minimal_settings(index_id);
        settings.complex_filter_parameter.mode_of_inheritance = ModeOfInheritance::CompHet;

        let result = run_filter(&dataset, &settings).expect("filter should succeed");
        assert_eq!(result.kept_variant_count, 0);
    }

    #[test]
    fn rejects_an_unknown_index_patient() {
        let mut builder = FixtureBuilder::default();
        builder.add_patient_with_analysis();
        let dataset = builder.build();

        let settings = minimal_settings(Uuid::from_u128(999_999));
        assert_eq!(run_filter(&dataset, &settings), Err(FilterEngineError::UnknownIndexPatient));
    }

    #[test]
    fn rejects_an_unavailable_paternal_patient() {
        let mut builder = FixtureBuilder::default();
        let (index_id, _) = builder.add_patient_with_analysis();
        let dataset = builder.build();

        let mut settings = minimal_settings(index_id);
        settings.complex_filter_parameter.paternal_uuid = Some(Uuid::from_u128(999_999));
        assert_eq!(
            run_filter(&dataset, &settings),
            Err(FilterEngineError::UnknownParentPatient { role: "paternal" })
        );
    }

    #[test]
    fn rejects_an_active_gnomad_filter() {
        let mut builder = FixtureBuilder::default();
        let (index_id, _) = builder.add_patient_with_analysis();
        let dataset = builder.build();

        let mut settings = minimal_settings(index_id);
        settings.simple_filter_parameter.is_gnomad_filter = true;
        assert_eq!(
            run_filter(&dataset, &settings),
            Err(FilterEngineError::GnomadFilterUnavailable)
        );
    }

    #[test]
    fn read_depth_filter_keeps_a_variant_with_no_derivable_depth() {
        let mut builder = FixtureBuilder::default();
        let (index_id, index_analysis) = builder.add_patient_with_analysis();
        let variant_id = builder.add_variant(Chromosome::Seven, 100, "A", "G");
        // No t_ref_count/t_alt_count/n_ref_count/n_alt_count annotations at all.
        builder.add_occurrence(variant_id, index_analysis, "het", &[]);
        let dataset = builder.build();

        let mut settings = minimal_settings(index_id);
        settings.simple_filter_parameter.is_read_depth_filter = true;
        settings.simple_filter_parameter.min_read_depth = Some(20);

        let result = run_filter(&dataset, &settings).expect("filter should succeed");
        assert_eq!(result.kept_variant_count, 1);
    }

    #[test]
    fn impact_filter_keeps_a_variant_matching_the_selected_severity() {
        let mut builder = FixtureBuilder::default();
        let (index_id, index_analysis) = builder.add_patient_with_analysis();
        let variant_id = builder.add_variant(Chromosome::Seven, 100, "A", "G");
        builder.add_occurrence(variant_id, index_analysis, "het", &[
            ("sequence_ontology", "stop_gained"),
        ]);
        let dataset = builder.build();

        let mut settings = minimal_settings(index_id);
        settings.simple_filter_parameter.is_impact_filter = true;
        settings.simple_filter_parameter.impact_set = vec![ImpactSeverity::High];

        let result = run_filter(&dataset, &settings).expect("filter should succeed");
        assert_eq!(result.kept_variant_count, 1);
    }

    #[test]
    fn impact_filter_uses_the_highest_of_several_consequences() {
        let mut builder = FixtureBuilder::default();
        let (index_id, index_analysis) = builder.add_patient_with_analysis();
        let variant_id = builder.add_variant(Chromosome::Seven, 100, "A", "G");
        let occurrence_id = builder.add_occurrence(variant_id, index_analysis, "het", &[]);
        // Two consequences on the same occurrence: synonymous (LOW) and missense (MED).
        builder.add_annotation(occurrence_id, "sequence_ontology", "synonymous_variant");
        builder.add_annotation(occurrence_id, "sequence_ontology", "missense_variant");
        let dataset = builder.build();

        let mut settings = minimal_settings(index_id);
        settings.simple_filter_parameter.is_impact_filter = true;
        settings.simple_filter_parameter.impact_set = vec![ImpactSeverity::Med];

        let result = run_filter(&dataset, &settings).expect("filter should succeed");
        assert_eq!(result.kept_variant_count, 1);
    }

    #[test]
    fn impact_filter_excludes_a_variant_with_a_different_severity() {
        let mut builder = FixtureBuilder::default();
        let (index_id, index_analysis) = builder.add_patient_with_analysis();
        let variant_id = builder.add_variant(Chromosome::Seven, 100, "A", "G");
        builder.add_occurrence(variant_id, index_analysis, "het", &[
            ("sequence_ontology", "synonymous_variant"),
        ]);
        let dataset = builder.build();

        let mut settings = minimal_settings(index_id);
        settings.simple_filter_parameter.is_impact_filter = true;
        settings.simple_filter_parameter.impact_set = vec![ImpactSeverity::High];

        let result = run_filter(&dataset, &settings).expect("filter should succeed");
        assert_eq!(result.kept_variant_count, 0);
    }

    #[test]
    fn impact_filter_excludes_a_variant_with_no_recognizable_consequence() {
        let mut builder = FixtureBuilder::default();
        let (index_id, index_analysis) = builder.add_patient_with_analysis();
        let variant_id = builder.add_variant(Chromosome::Seven, 100, "A", "G");
        // No sequence_ontology annotation at all.
        builder.add_occurrence(variant_id, index_analysis, "het", &[]);
        let dataset = builder.build();

        let mut settings = minimal_settings(index_id);
        settings.simple_filter_parameter.is_impact_filter = true;
        settings.simple_filter_parameter.impact_set = vec![ImpactSeverity::High];

        let result = run_filter(&dataset, &settings).expect("filter should succeed");
        assert_eq!(result.kept_variant_count, 0);
    }
}
