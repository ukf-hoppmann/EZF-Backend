mod common;

use common::{ FixtureBuilder, minimal_settings };
use VariantFilter::{
    Application::filter_engine::run_filter,
    Domain::Chromosome,
    Entities::SnvFilter::ModeOfInheritance,
};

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

/// Two heterozygous BRCA1 variants in the index; `father_carries`/`mother_carries` say which of
/// the two (a, b) each parent also carries. `None` means that parent is not part of the family.
fn comp_het_family(
    father_carries: Option<(bool, bool)>,
    mother_carries: Option<(bool, bool)>
) -> (FixtureBuilder, uuid::Uuid, Option<uuid::Uuid>, Option<uuid::Uuid>) {
    let mut builder = FixtureBuilder::default();
    let (index_id, index_analysis) = builder.add_patient_with_analysis();
    let variant_a = builder.add_variant(Chromosome::Seven, 100, "A", "G");
    let variant_b = builder.add_variant(Chromosome::Seven, 200, "C", "T");
    builder.add_occurrence(variant_a, index_analysis, "het", &[("hugo_symbol", "BRCA1")]);
    builder.add_occurrence(variant_b, index_analysis, "het", &[("hugo_symbol", "BRCA1")]);

    let mut add_parent = |carries: Option<(bool, bool)>| {
        carries.map(|(carries_a, carries_b)| {
            let (parent_id, parent_analysis) = builder.add_patient_with_analysis();
            if carries_a {
                builder.add_occurrence(variant_a, parent_analysis, "het", &[]);
            }
            if carries_b {
                builder.add_occurrence(variant_b, parent_analysis, "het", &[]);
            }
            parent_id
        })
    };
    let father_id = add_parent(father_carries);
    let mother_id = add_parent(mother_carries);
    (builder, index_id, father_id, mother_id)
}

fn run_comp_het(
    father_carries: Option<(bool, bool)>,
    mother_carries: Option<(bool, bool)>,
    configure: impl Fn(&mut VariantFilter::Entities::SnvFilter::FilterSettings)
) -> usize {
    let (builder, index_id, father_id, mother_id) = comp_het_family(father_carries, mother_carries);
    let dataset = builder.build();
    let mut settings = minimal_settings(index_id);
    settings.complex_filter_parameter.mode_of_inheritance = ModeOfInheritance::CompHet;
    settings.complex_filter_parameter.paternal_uuid = father_id;
    settings.complex_filter_parameter.maternal_uuid = mother_id;
    configure(&mut settings);
    run_filter(&dataset, &settings).expect("filter should succeed").kept_variant_count
}

#[test]
fn comp_het_duo_with_father_keeps_a_pair_inherited_from_him() {
    assert_eq!(run_comp_het(Some((true, true)), None, |_| {}), 2);
}

#[test]
fn comp_het_duo_with_mother_gates_a_de_novo_component_by_the_flag() {
    assert_eq!(run_comp_het(None, Some((true, false)), |_| {}), 0);
    assert_eq!(
        run_comp_het(None, Some((true, false)), |settings| {
            settings.complex_filter_parameter.check_for_denovo = true;
        }),
        2
    );
}

#[test]
fn comp_het_trio_keeps_a_pair_with_one_component_from_each_parent() {
    assert_eq!(run_comp_het(Some((true, false)), Some((false, true)), |_| {}), 2);
}

#[test]
fn comp_het_trio_excludes_an_unsourced_pair_without_de_novo() {
    assert_eq!(run_comp_het(Some((false, false)), Some((false, false)), |_| {}), 0);
}

#[test]
fn comp_het_trio_disease_known_requires_father_only_and_mother_only_components() {
    let both_known = |settings: &mut VariantFilter::Entities::SnvFilter::FilterSettings| {
        settings.complex_filter_parameter.paternal_disease_known = true;
        settings.complex_filter_parameter.maternal_disease_known = true;
    };
    assert_eq!(run_comp_het(Some((true, false)), Some((false, true)), both_known), 2);
    assert_eq!(run_comp_het(Some((true, true)), Some((false, true)), both_known), 0);
}
