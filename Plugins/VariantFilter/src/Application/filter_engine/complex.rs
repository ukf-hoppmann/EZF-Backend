use crate::{
    Domain::{
        annotation::AnnotationValuesByName,
        moi::{ self, FamilyEvidence, MoiOptions, SnvKey, ZygosityCall, classify_presence },
        raw_data::SimpleVariantRecord,
        variant_map::VariantMap,
    },
    Entities::SnvFilter::{ ComplexFilterParameter, ModeOfInheritance },
};
use super::simple::{ ReducedVariant, extract_zygosity };
use std::collections::{ BTreeSet, HashMap };
use uuid::Uuid;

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
pub(super) fn build_patient_snv_index(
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

pub(super) fn evaluate_complex_filter(
    reduced: &[ReducedVariant],
    complex_params: &ComplexFilterParameter,
    options: &MoiOptions,
    annotations_by_occurrence: &HashMap<Uuid, AnnotationValuesByName>,
    patient_snv_index: &HashMap<Uuid, HashMap<SnvKey, Uuid>>
) -> BTreeSet<Uuid> {
    let zygosity_of = |parent_id: Uuid, key: &SnvKey| {
        parent_zygosity_call(patient_snv_index, annotations_by_occurrence, parent_id, key)
    };
    let family = Family {
        father: complex_params.paternal_uuid,
        mother: complex_params.maternal_uuid,
        stringent: complex_params.stringent,
        options,
    };

    match complex_params.mode_of_inheritance {
        ModeOfInheritance::Dom => evaluate_single_variant_mode(reduced, &family, &zygosity_of, moi::dom_outcome),
        ModeOfInheritance::Rec => evaluate_single_variant_mode(reduced, &family, &zygosity_of, moi::rec_outcome),
        ModeOfInheritance::CompHet => evaluate_comp_het(reduced, &family, &zygosity_of),
    }
}

struct Family<'a> {
    father: Option<Uuid>,
    mother: Option<Uuid>,
    stringent: bool,
    options: &'a MoiOptions,
}

/// DOM/REC: every candidate is decided on its own, from its own and its parents' zygosity.
fn evaluate_single_variant_mode(
    reduced: &[ReducedVariant],
    family: &Family,
    zygosity_of: &impl Fn(Uuid, &SnvKey) -> ZygosityCall,
    outcome_of: fn(&FamilyEvidence, &MoiOptions) -> Option<moi::MoiOutcome>
) -> BTreeSet<Uuid> {
    let mut kept = BTreeSet::new();
    for candidate in reduced {
        let evidence = FamilyEvidence {
            index: candidate.zygosity,
            father: family.father.map(|parent_id| zygosity_of(parent_id, &candidate.key)),
            mother: family.mother.map(|parent_id| zygosity_of(parent_id, &candidate.key)),
        };
        let outcome = outcome_of(&evidence, family.options);
        if passes_gene_moi_gate(&candidate.genes, outcome, family.stringent) {
            kept.insert(candidate.occurrence_id);
        }
    }
    kept
}

/// COMP_HET: pairs of distinct heterozygous candidates within the same gene are evaluated
/// together; both occurrences of a matching pair are kept.
fn evaluate_comp_het(
    reduced: &[ReducedVariant],
    family: &Family,
    zygosity_of: &impl Fn(Uuid, &SnvKey) -> ZygosityCall
) -> BTreeSet<Uuid> {
    let mut by_gene: HashMap<String, Vec<usize>> = HashMap::new();
    for (index, candidate) in reduced.iter().enumerate() {
        if candidate.zygosity != ZygosityCall::Het {
            continue;
        }
        for gene in &candidate.genes {
            by_gene.entry(gene.to_ascii_uppercase()).or_default().push(index);
        }
    }

    let mut kept = BTreeSet::new();
    for (gene, indices) in &mut by_gene {
        indices.sort_unstable();
        indices.dedup();

        for (position, &first) in indices.iter().enumerate() {
            for &second in &indices[position + 1..] {
                let a = &reduced[first];
                let b = &reduced[second];
                if a.key == b.key {
                    continue;
                }
                let outcome = comp_het_pair_outcome(&a.key, &b.key, family, zygosity_of);
                if moi::apply_gene_moi_gate(outcome, gene, family.stringent).is_some() {
                    kept.insert(a.occurrence_id);
                    kept.insert(b.occurrence_id);
                }
            }
        }
    }
    kept
}

fn comp_het_pair_outcome(
    a: &SnvKey,
    b: &SnvKey,
    family: &Family,
    zygosity_of: &impl Fn(Uuid, &SnvKey) -> ZygosityCall
) -> Option<moi::MoiOutcome> {
    match (family.father, family.mother) {
        (None, None) => Some(moi::comp_het_index_only_outcome()),
        (Some(parent_id), None) | (None, Some(parent_id)) =>
            moi::comp_het_duo_outcome(zygosity_of(parent_id, a), zygosity_of(parent_id, b), family.options),
        (Some(father_id), Some(mother_id)) => {
            let component_a = (zygosity_of(father_id, a), zygosity_of(mother_id, a));
            let component_b = (zygosity_of(father_id, b), zygosity_of(mother_id, b));
            moi::comp_het_trio_outcome(component_a, component_b, family.options).filter(|_| {
                moi::comp_het_disease_known_satisfied(component_a, component_b, family.options)
            })
        }
    }
}
