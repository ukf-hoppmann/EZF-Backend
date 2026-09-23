/// Pure Mode-of-Inheritance (MOI) classification rules (`EZF-EFI-T-008`).
///
/// This module has no knowledge of the REST contract, the session cache, or I/O — only
/// `crate::Domain` types (`Zygosity`, `SimpleVariantRecord`/`Chromosome`) plus `std`, matching
/// `ARCH-PLUG-005`'s requirement that `Domain/` never import `Entities`. It implements the
/// "Complex MOI filter" and "MOI test matrix" sections of
/// `docs/guides/variant-filter-contract.md`.
///
/// # Building blocks
///
/// - [`SnvKey`] + [`snv_matches`]: the four-field SNV identity used for matching a variant
///   across patients (chromosome, position, reference allele, alternate allele).
/// - [`ZygosityCall`] + [`classify_presence`]: turns "does patient X carry this SNV, and how"
///   into one of `Wt` (absent — the data model stores variants, not wild types, so absence
///   means wild type), `Het`, `Hom` (LOH normalizes to `Hom`), or `Indeterminate` (`unk`,
///   ignored as a fallback and never a positive match, per the contract).
/// - [`FamilyEvidence`] + [`dom_outcome`]/[`rec_outcome`]: Index-only/Duo/Trio evaluation for
///   `DOM`/`REC`, including the `paternalDiseaseKnown`/`maternalDiseaseKnown` truth table.
/// - [`comp_het_duo_outcome`]/[`comp_het_trio_outcome`]/[`comp_het_disease_known_satisfied`]:
///   the `COMP_HET` evaluation. Gene grouping (finding the two heterozygous index components in
///   the same gene) is not a MOI rule and stays in `Application/filter_engine/complex.rs`.
/// - [`GeneMoiStatus`]/[`gene_moi_status`]/[`apply_gene_moi_gate`]: the "Gene-MOI and Stringent"
///   section — a deliberately prepared checker that always returns `NotKnown` until a validated
///   gene-MOI source is connected (`EZF-EFI-S-004`), plus the `stringent` gate applied on top of
///   an already-accepted zygosity/family match.
///
/// # Documented interpretation choices
///
/// The contract's truth tables describe representative rows, not every cell. Where a case is
/// left implicit, this module resolves it conservatively and says so at the call site:
/// - `Indeterminate` (`unk`) evidence for any parent never yields a positive match — it is
///   treated the same as "cannot decide", not as `Wt` and not as a carrier.
/// - A `DOM` trio where both parents carry the variant is treated as `Parental` (the table only
///   states "exactly one carries"; the dominant condition is still satisfied when both do).
/// - `Hom`/`Loh` are always equivalent for zygosity purposes (LOH normalizes to `HOM`).
use crate::Domain::annotation::Zygosity;
use crate::Domain::raw_data::{ Chromosome, SimpleVariantRecord };

/// The four-field identity two SNVs are compared by (chromosome, position, reference allele,
/// alternate allele). CNV matching is out of scope.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SnvKey {
    pub chromosome: Chromosome,
    pub position: i64,
    pub reference_allele: String,
    pub alt_allele: String,
}

impl SnvKey {
    pub fn from_variant(variant: &SimpleVariantRecord) -> Self {
        Self {
            chromosome: variant.chromosome,
            position: variant.start_position,
            reference_allele: variant.reference_allele.clone(),
            alt_allele: variant.alt_allele.clone(),
        }
    }
}

/// Two SNVs match only when chromosome, position, reference allele, and alternate allele are
/// equal.
pub fn snv_matches(a: &SimpleVariantRecord, b: &SimpleVariantRecord) -> bool {
    SnvKey::from_variant(a) == SnvKey::from_variant(b)
}

/// The effective zygosity of one SNV in one patient, for MOI purposes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZygosityCall {
    /// No matching SNV was found for this patient. The data model stores variants, not wild
    /// types, so absence is treated as wild type.
    Wt,
    Het,
    /// Covers both `Hom` and `Loh` — LOH is treated as homozygous for this filter.
    Hom,
    /// The matching SNV exists but its zygosity annotation is `unk`. Ignored as a fallback
    /// case; never produces a positive MOI match.
    Indeterminate,
}

/// Classifies a patient's zygosity for one SNV. `None` means no matching occurrence was found
/// for that patient (wild type); `Some(zygosity)` is the annotation on the matching occurrence.
pub fn classify_presence(zygosity: Option<Zygosity>) -> ZygosityCall {
    match zygosity {
        None => ZygosityCall::Wt,
        Some(Zygosity::Het) => ZygosityCall::Het,
        Some(Zygosity::Hom) | Some(Zygosity::Loh) => ZygosityCall::Hom,
        Some(Zygosity::Unk) => ZygosityCall::Indeterminate,
    }
}

fn carries(call: ZygosityCall) -> bool {
    matches!(call, ZygosityCall::Het | ZygosityCall::Hom)
}

/// Zygosity evidence for one candidate SNV across Index-only/Duo/Trio: `father`/`mother` are
/// `None` when that parent was not selected (Index-only: both `None`; Duo: exactly one `Some`;
/// Trio: both `Some`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FamilyEvidence {
    pub index: ZygosityCall,
    pub father: Option<ZygosityCall>,
    pub mother: Option<ZygosityCall>,
}

/// The classification of an accepted MOI match. `IndexCondition` is the Index-only case: no
/// parent evidence exists, only the index zygosity condition was evaluated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoiOutcome {
    IndexCondition,
    Parental,
    DeNovo,
}

/// The complex-filter options that gate a candidate beyond raw zygosity evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MoiOptions {
    pub check_for_denovo: bool,
    pub paternal_disease_known: bool,
    pub maternal_disease_known: bool,
}

/// `DOM` starts from an index heterozygous variant.
pub fn dom_outcome(evidence: &FamilyEvidence, options: &MoiOptions) -> Option<MoiOutcome> {
    if evidence.index != ZygosityCall::Het {
        return None;
    }
    match (evidence.father, evidence.mother) {
        (None, None) => Some(MoiOutcome::IndexCondition),
        (Some(father), None) => dom_duo(father, true, options),
        (None, Some(mother)) => dom_duo(mother, false, options),
        (Some(father), Some(mother)) => dom_trio(father, mother, options),
    }
}

fn dom_duo(parent: ZygosityCall, parent_is_father: bool, options: &MoiOptions) -> Option<MoiOutcome> {
    let disease_known = if parent_is_father {
        options.paternal_disease_known
    } else {
        options.maternal_disease_known
    };
    match parent {
        ZygosityCall::Indeterminate => None,
        // The known-disease dominant parent must carry the SNV as HET specifically.
        ZygosityCall::Hom if disease_known => None,
        ZygosityCall::Het | ZygosityCall::Hom => Some(MoiOutcome::Parental),
        ZygosityCall::Wt => {
            if disease_known || !options.check_for_denovo {
                None
            } else {
                Some(MoiOutcome::DeNovo)
            }
        }
    }
}

fn dom_trio(father: ZygosityCall, mother: ZygosityCall, options: &MoiOptions) -> Option<MoiOutcome> {
    if father == ZygosityCall::Indeterminate || mother == ZygosityCall::Indeterminate {
        return None;
    }

    // Both known-disease flags together are invalid for DOM (contract: "Both known-disease
    // flags are invalid for DOM and REC").
    if options.paternal_disease_known && options.maternal_disease_known {
        return None;
    }
    if options.paternal_disease_known || options.maternal_disease_known {
        let (required, other) = if options.paternal_disease_known {
            (father, mother)
        } else {
            (mother, father)
        };
        return if required == ZygosityCall::Het && other == ZygosityCall::Wt {
            Some(MoiOutcome::Parental)
        } else {
            None
        };
    }

    match (carries(father), carries(mother)) {
        (false, false) => {
            if options.check_for_denovo { Some(MoiOutcome::DeNovo) } else { None }
        }
        _ => Some(MoiOutcome::Parental),
    }
}

/// `REC` starts from an index homozygous variant (LOH counts as homozygous).
pub fn rec_outcome(evidence: &FamilyEvidence, options: &MoiOptions) -> Option<MoiOutcome> {
    if evidence.index != ZygosityCall::Hom {
        return None;
    }
    match (evidence.father, evidence.mother) {
        (None, None) => Some(MoiOutcome::IndexCondition),
        (Some(father), None) => rec_duo(father, true, options),
        (None, Some(mother)) => rec_duo(mother, false, options),
        (Some(father), Some(mother)) => rec_trio(father, mother, options),
    }
}

fn rec_duo(parent: ZygosityCall, parent_is_father: bool, options: &MoiOptions) -> Option<MoiOutcome> {
    let disease_known = if parent_is_father {
        options.paternal_disease_known
    } else {
        options.maternal_disease_known
    };
    match parent {
        ZygosityCall::Indeterminate => None,
        // The known-disease recessive parent must be HOM; HET is not sufficient.
        ZygosityCall::Het if disease_known => None,
        ZygosityCall::Het | ZygosityCall::Hom => Some(MoiOutcome::Parental),
        ZygosityCall::Wt => {
            if disease_known || !options.check_for_denovo {
                None
            } else {
                Some(MoiOutcome::DeNovo)
            }
        }
    }
}

fn rec_trio(father: ZygosityCall, mother: ZygosityCall, options: &MoiOptions) -> Option<MoiOutcome> {
    if father == ZygosityCall::Indeterminate || mother == ZygosityCall::Indeterminate {
        return None;
    }

    if options.paternal_disease_known && options.maternal_disease_known {
        return None;
    }
    if options.paternal_disease_known || options.maternal_disease_known {
        let (required, other) = if options.paternal_disease_known {
            (father, mother)
        } else {
            (mother, father)
        };
        // The affected parent must be HOM; the other may be HET but must not be HOM.
        return if required == ZygosityCall::Hom && other != ZygosityCall::Hom {
            Some(MoiOutcome::Parental)
        } else {
            None
        };
    }

    match (carries(father), carries(mother)) {
        (true, true) => Some(MoiOutcome::Parental),
        _ => {
            if options.check_for_denovo { Some(MoiOutcome::DeNovo) } else { None }
        }
    }
}

/// `COMP_HET` requires two distinct heterozygous index variants in the same gene; gene grouping
/// happens in `Application/filter_engine/complex.rs`. Index-only just needs that condition.
pub fn comp_het_index_only_outcome() -> MoiOutcome {
    MoiOutcome::IndexCondition
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ComponentEvidence {
    Sourced,
    DeNovoCandidate,
    Indeterminate,
}

fn duo_component_evidence(parent: ZygosityCall) -> ComponentEvidence {
    match parent {
        ZygosityCall::Het | ZygosityCall::Hom => ComponentEvidence::Sourced,
        ZygosityCall::Wt => ComponentEvidence::DeNovoCandidate,
        ZygosityCall::Indeterminate => ComponentEvidence::Indeterminate,
    }
}

/// Duo `COMP_HET`: each of the two heterozygous index components is independently HET/HOM or
/// WT in the selected parent. A pair with both components inherited is `Parental`; a pair with
/// at least one de-novo component is `DeNovo` (gated by `check_for_denovo`); an indeterminate
/// component (parent zygosity `unk`) always rejects the pair.
pub fn comp_het_duo_outcome(
    component_a_parent: ZygosityCall,
    component_b_parent: ZygosityCall,
    options: &MoiOptions
) -> Option<MoiOutcome> {
    let a = duo_component_evidence(component_a_parent);
    let b = duo_component_evidence(component_b_parent);
    if a == ComponentEvidence::Indeterminate || b == ComponentEvidence::Indeterminate {
        return None;
    }
    let any_de_novo =
        a == ComponentEvidence::DeNovoCandidate || b == ComponentEvidence::DeNovoCandidate;
    if any_de_novo {
        if options.check_for_denovo { Some(MoiOutcome::DeNovo) } else { None }
    } else {
        Some(MoiOutcome::Parental)
    }
}

/// Whether either parent is a source of one `COMP_HET` component: "a parent is a source of a
/// component if that parent has the same SNV as HET or HOM." Returns `None` when either
/// parent's zygosity is indeterminate (cannot decide).
fn trio_component_has_source(father: ZygosityCall, mother: ZygosityCall) -> Option<bool> {
    if father == ZygosityCall::Indeterminate || mother == ZygosityCall::Indeterminate {
        return None;
    }
    Some(carries(father) || carries(mother))
}

/// Trio `COMP_HET`: both components sourced by a parent (any of F/F, F/M, M/F, M/M) is fully
/// `Parental`; exactly one component sourced is a mixed inherited/de-novo pair (`DeNovo`,
/// gated); neither sourced is fully `DeNovo` (gated).
pub fn comp_het_trio_outcome(
    component_a: (ZygosityCall, ZygosityCall),
    component_b: (ZygosityCall, ZygosityCall),
    options: &MoiOptions
) -> Option<MoiOutcome> {
    let a_has_source = trio_component_has_source(component_a.0, component_a.1)?;
    let b_has_source = trio_component_has_source(component_b.0, component_b.1)?;

    match (a_has_source, b_has_source) {
        (true, true) => Some(MoiOutcome::Parental),
        _ => {
            if options.check_for_denovo { Some(MoiOutcome::DeNovo) } else { None }
        }
    }
}

/// A component is sourced exclusively by the father when the father carries it (HET/HOM) and
/// the mother is wild type for it, and vice versa.
fn father_only(component: (ZygosityCall, ZygosityCall)) -> bool {
    carries(component.0) && component.1 == ZygosityCall::Wt
}

fn mother_only(component: (ZygosityCall, ZygosityCall)) -> bool {
    carries(component.1) && component.0 == ZygosityCall::Wt
}

/// The `paternalDiseaseKnown`/`maternalDiseaseKnown` constraint for `COMP_HET`: each enabled
/// known-disease parent must supply at least one distinct component; a component used to meet
/// paternal inheritance must be wild type in the mother, and vice versa. Both flags together
/// are only valid when father and mother each supply a different component. Call this in
/// addition to [`comp_het_trio_outcome`] — it does not evaluate `check_for_denovo` or basic
/// zygosity, only the disease-known constraint.
pub fn comp_het_disease_known_satisfied(
    component_a: (ZygosityCall, ZygosityCall),
    component_b: (ZygosityCall, ZygosityCall),
    options: &MoiOptions
) -> bool {
    match (options.paternal_disease_known, options.maternal_disease_known) {
        (false, false) => true,
        (true, false) => father_only(component_a) || father_only(component_b),
        (false, true) => mother_only(component_a) || mother_only(component_b),
        (true, true) =>
            (father_only(component_a) && mother_only(component_b)) ||
                (father_only(component_b) && mother_only(component_a)),
    }
}

/// Gene-level MOI knowledge, separate from the zygosity-derived candidate mode evaluated above.
/// `EZF-EFI-S-004` replaces [`gene_moi_status`] with a real, validated source; that later change
/// must not alter this filter contract, so callers only ever see this enum and the gate below.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneMoiStatus {
    NotKnown,
}

/// Deliberately prepared but not yet connected to any gene-MOI source: every gene resolves to
/// `NotKnown` until `EZF-EFI-S-004` lands.
pub fn gene_moi_status(_gene: &str) -> GeneMoiStatus {
    GeneMoiStatus::NotKnown
}

/// Applies the `stringent` option to an already-accepted MOI outcome for one gene. Without
/// `stringent`, `NotKnown` does not remove a candidate. With `stringent`, `NotKnown` removes it
/// from the beginning — which, until a real gene-MOI source exists, means `stringent` rejects
/// every candidate (every gene is `NotKnown`). `outcome` is passed through unchanged (including
/// `None`) when the gate does not apply.
pub fn apply_gene_moi_gate(
    outcome: Option<MoiOutcome>,
    gene: &str,
    stringent: bool
) -> Option<MoiOutcome> {
    let outcome = outcome?;
    if stringent && gene_moi_status(gene) == GeneMoiStatus::NotKnown {
        return None;
    }
    Some(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ZygosityCall::{ Het, Hom, Indeterminate, Wt };

    fn options(check_for_denovo: bool) -> MoiOptions {
        MoiOptions {
            check_for_denovo,
            paternal_disease_known: false,
            maternal_disease_known: false,
        }
    }

    fn evidence(index: ZygosityCall, father: Option<ZygosityCall>, mother: Option<ZygosityCall>) -> FamilyEvidence {
        FamilyEvidence { index, father, mother }
    }

    // ---- classify_presence / snv_matches ----

    #[test]
    fn classifies_zygosity_including_loh_and_unk() {
        assert_eq!(classify_presence(None), Wt);
        assert_eq!(classify_presence(Some(Zygosity::Het)), Het);
        assert_eq!(classify_presence(Some(Zygosity::Hom)), Hom);
        assert_eq!(classify_presence(Some(Zygosity::Loh)), Hom);
        assert_eq!(classify_presence(Some(Zygosity::Unk)), Indeterminate);
    }

    // ---- DOM ----

    #[test]
    fn dom_index_only_matches_on_het_index_alone() {
        assert_eq!(
            dom_outcome(&evidence(Het, None, None), &options(false)),
            Some(MoiOutcome::IndexCondition)
        );
    }

    #[test]
    fn dom_requires_het_index() {
        assert_eq!(dom_outcome(&evidence(Hom, None, None), &options(false)), None);
        assert_eq!(dom_outcome(&evidence(Wt, None, None), &options(false)), None);
        assert_eq!(dom_outcome(&evidence(Indeterminate, None, None), &options(false)), None);
    }

    #[test]
    fn dom_duo_parent_carrier_is_parental() {
        assert_eq!(
            dom_outcome(&evidence(Het, Some(Het), None), &options(false)),
            Some(MoiOutcome::Parental)
        );
        assert_eq!(
            dom_outcome(&evidence(Het, None, Some(Hom)), &options(false)),
            Some(MoiOutcome::Parental)
        );
    }

    #[test]
    fn dom_duo_wt_parent_is_de_novo_only_when_flag_set() {
        assert_eq!(dom_outcome(&evidence(Het, Some(Wt), None), &options(false)), None);
        assert_eq!(
            dom_outcome(&evidence(Het, Some(Wt), None), &options(true)),
            Some(MoiOutcome::DeNovo)
        );
    }

    #[test]
    fn dom_duo_indeterminate_parent_never_matches() {
        assert_eq!(dom_outcome(&evidence(Het, Some(Indeterminate), None), &options(true)), None);
    }

    #[test]
    fn dom_trio_exactly_one_parental_carrier_is_parental() {
        assert_eq!(
            dom_outcome(&evidence(Het, Some(Het), Some(Wt)), &options(false)),
            Some(MoiOutcome::Parental)
        );
    }

    #[test]
    fn dom_trio_both_wt_is_de_novo_gated_by_flag() {
        assert_eq!(dom_outcome(&evidence(Het, Some(Wt), Some(Wt)), &options(false)), None);
        assert_eq!(
            dom_outcome(&evidence(Het, Some(Wt), Some(Wt)), &options(true)),
            Some(MoiOutcome::DeNovo)
        );
    }

    #[test]
    fn dom_paternal_disease_known_requires_het_father_and_wt_mother() {
        let mut opts = options(false);
        opts.paternal_disease_known = true;
        assert_eq!(
            dom_outcome(&evidence(Het, Some(Het), Some(Wt)), &opts),
            Some(MoiOutcome::Parental)
        );
        assert_eq!(dom_outcome(&evidence(Het, Some(Hom), Some(Wt)), &opts), None);
        assert_eq!(dom_outcome(&evidence(Het, Some(Het), Some(Het)), &opts), None);
    }

    #[test]
    fn dom_both_disease_known_flags_are_invalid() {
        let mut opts = options(false);
        opts.paternal_disease_known = true;
        opts.maternal_disease_known = true;
        assert_eq!(dom_outcome(&evidence(Het, Some(Het), Some(Wt)), &opts), None);
    }

    // ---- REC ----

    #[test]
    fn rec_index_only_matches_on_hom_index_alone() {
        assert_eq!(
            rec_outcome(&evidence(Hom, None, None), &options(false)),
            Some(MoiOutcome::IndexCondition)
        );
    }

    #[test]
    fn rec_requires_hom_index() {
        assert_eq!(rec_outcome(&evidence(Het, None, None), &options(false)), None);
    }

    #[test]
    fn rec_trio_both_carriers_is_full_parental() {
        assert_eq!(
            rec_outcome(&evidence(Hom, Some(Het), Some(Het)), &options(false)),
            Some(MoiOutcome::Parental)
        );
    }

    #[test]
    fn rec_trio_exactly_one_carrier_is_de_novo_contribution_gated() {
        assert_eq!(rec_outcome(&evidence(Hom, Some(Het), Some(Wt)), &options(false)), None);
        assert_eq!(
            rec_outcome(&evidence(Hom, Some(Het), Some(Wt)), &options(true)),
            Some(MoiOutcome::DeNovo)
        );
    }

    #[test]
    fn rec_maternal_disease_known_requires_hom_mother_and_non_hom_father() {
        let mut opts = options(false);
        opts.maternal_disease_known = true;
        assert_eq!(
            rec_outcome(&evidence(Hom, Some(Het), Some(Hom)), &opts),
            Some(MoiOutcome::Parental)
        );
        assert_eq!(rec_outcome(&evidence(Hom, Some(Hom), Some(Hom)), &opts), None);
        assert_eq!(rec_outcome(&evidence(Hom, Some(Het), Some(Het)), &opts), None);
    }

    // ---- COMP_HET ----

    #[test]
    fn comp_het_duo_both_inherited_is_parental() {
        assert_eq!(comp_het_duo_outcome(Het, Hom, &options(false)), Some(MoiOutcome::Parental));
    }

    #[test]
    fn comp_het_duo_one_de_novo_component_is_gated_by_flag() {
        assert_eq!(comp_het_duo_outcome(Het, Wt, &options(false)), None);
        assert_eq!(comp_het_duo_outcome(Het, Wt, &options(true)), Some(MoiOutcome::DeNovo));
    }

    #[test]
    fn comp_het_duo_indeterminate_component_never_matches() {
        assert_eq!(comp_het_duo_outcome(Het, Indeterminate, &options(true)), None);
    }

    #[test]
    fn comp_het_trio_both_components_sourced_is_fully_parental() {
        assert_eq!(
            comp_het_trio_outcome((Het, Wt), (Wt, Het), &options(false)),
            Some(MoiOutcome::Parental)
        );
    }

    #[test]
    fn comp_het_trio_one_component_unsourced_is_mixed_and_gated() {
        assert_eq!(comp_het_trio_outcome((Het, Wt), (Wt, Wt), &options(false)), None);
        assert_eq!(
            comp_het_trio_outcome((Het, Wt), (Wt, Wt), &options(true)),
            Some(MoiOutcome::DeNovo)
        );
    }

    #[test]
    fn comp_het_trio_neither_component_sourced_is_de_novo_and_gated() {
        assert_eq!(comp_het_trio_outcome((Wt, Wt), (Wt, Wt), &options(false)), None);
        assert_eq!(
            comp_het_trio_outcome((Wt, Wt), (Wt, Wt), &options(true)),
            Some(MoiOutcome::DeNovo)
        );
    }

    #[test]
    fn comp_het_disease_known_needs_distinct_components_for_both_flags() {
        let mut opts = options(true);
        opts.paternal_disease_known = true;
        opts.maternal_disease_known = true;
        // component_a sourced by father only, component_b sourced by mother only.
        assert!(comp_het_disease_known_satisfied((Het, Wt), (Wt, Het), &opts));
        // Both components sourced by the same parent does not satisfy both flags.
        assert!(!comp_het_disease_known_satisfied((Het, Wt), (Het, Wt), &opts));
    }

    #[test]
    fn comp_het_disease_known_single_flag_needs_one_matching_component() {
        let mut opts = options(true);
        opts.paternal_disease_known = true;
        assert!(comp_het_disease_known_satisfied((Het, Wt), (Wt, Het), &opts));
        assert!(!comp_het_disease_known_satisfied((Wt, Het), (Wt, Het), &opts));
    }

    // ---- Gene-MOI / Stringent ----

    #[test]
    fn gene_moi_status_is_always_not_known() {
        assert_eq!(gene_moi_status("BRCA1"), GeneMoiStatus::NotKnown);
    }

    #[test]
    fn without_stringent_a_match_survives_not_known_gene_moi() {
        assert_eq!(
            apply_gene_moi_gate(Some(MoiOutcome::Parental), "BRCA1", false),
            Some(MoiOutcome::Parental)
        );
    }

    #[test]
    fn with_stringent_a_match_is_rejected_by_not_known_gene_moi() {
        assert_eq!(apply_gene_moi_gate(Some(MoiOutcome::Parental), "BRCA1", true), None);
    }

    #[test]
    fn stringent_gate_passes_through_an_already_absent_match() {
        assert_eq!(apply_gene_moi_gate(None, "BRCA1", true), None);
        assert_eq!(apply_gene_moi_gate(None, "BRCA1", false), None);
    }
}
