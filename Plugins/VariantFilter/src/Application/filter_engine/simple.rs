use crate::{
    Domain::{
        annotation::{ AnnotationValuesByName, TypedAnnotationValue, Zygosity },
        derived::{
            ImpactSeverity as DomainImpactSeverity,
            resolve_impact_severity,
            resolve_read_depth,
        },
        moi::{ SnvKey, ZygosityCall, classify_presence },
        raw_data::SimpleVariantRecord,
        variant_map::SnvDataset,
    },
    Entities::SnvFilter::{ CustomFilter, ImpactSeverity, SimpleFilterParameter },
};
use super::{
    comparators::{ NumberOp, compare_number, is_one_of, list_intersects_text },
    custom::passes_custom_filters,
};
use std::collections::HashMap;
use uuid::Uuid;

/// One index variant surviving simple+custom reduction, ready for MOI evaluation.
pub(super) struct ReducedVariant {
    pub(super) occurrence_id: Uuid,
    pub(super) key: SnvKey,
    pub(super) zygosity: ZygosityCall,
    pub(super) genes: Vec<String>,
}

pub(super) fn reduce_index_variants(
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

        if !passes_simple_filters(annotations, simple_params) {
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

/// Each active filter prepares its value from the annotations, decides how a missing value is
/// treated, and hands the comparison itself to `comparators`.
fn passes_simple_filters(annotations: &AnnotationValuesByName, params: &SimpleFilterParameter) -> bool {
    if params.is_panel_filter || params.is_lookup_filter {
        let genes = extract_genes(annotations);
        if params.is_panel_filter && !list_intersects_text(&genes, &params.panel_gene_set) {
            return false;
        }
        if params.is_lookup_filter && !list_intersects_text(&genes, &params.lookup_gene_set) {
            return false;
        }
    }
    if params.is_read_depth_filter && let Some(min_depth) = params.min_read_depth {
        let depth = resolve_read_depth(
            annotation_integer(annotations, "t_ref_count"),
            annotation_integer(annotations, "t_alt_count"),
            annotation_integer(annotations, "n_ref_count"),
            annotation_integer(annotations, "n_alt_count")
        );
        // Missing evidence must never exclude a variant: `depth == None` passes.
        if depth.is_some_and(|depth| !compare_number(depth, &NumberOp::Ge(min_depth))) {
            return false;
        }
    }
    if params.is_impact_filter && !params.impact_set.is_empty() {
        // No recognizable consequence cannot satisfy an active impact filter.
        let Some(severity) = resolve_impact_severity(sequence_ontology_terms(annotations)) else {
            return false;
        };
        if !is_one_of(&map_domain_severity(severity), &params.impact_set) {
            return false;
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

pub(super) fn extract_zygosity(annotations: &AnnotationValuesByName) -> Option<Zygosity> {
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
