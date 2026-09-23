mod common;

use common::{ FixtureBuilder, minimal_settings };
use VariantFilter::{
    Application::filter_engine::run_filter,
    Domain::Chromosome,
    Entities::SnvFilter::ImpactSeverity,
};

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

#[test]
fn panel_filter_keeps_a_selected_gene_ignoring_case() {
    let mut builder = FixtureBuilder::default();
    let (index_id, index_analysis) = builder.add_patient_with_analysis();
    let variant_id = builder.add_variant(Chromosome::Seven, 100, "A", "G");
    builder.add_occurrence(variant_id, index_analysis, "het", &[("hugo_symbol", "BRCA1")]);
    let dataset = builder.build();

    let mut settings = minimal_settings(index_id);
    settings.simple_filter_parameter.is_panel_filter = true;
    settings.simple_filter_parameter.panel_gene_set = vec!["brca1".into(), "TP53".into()];

    let result = run_filter(&dataset, &settings).expect("filter should succeed");
    assert_eq!(result.kept_variant_count, 1);
}

#[test]
fn lookup_filter_keeps_only_variants_in_the_lookup_genes() {
    let mut builder = FixtureBuilder::default();
    let (index_id, index_analysis) = builder.add_patient_with_analysis();
    let in_lookup = builder.add_variant(Chromosome::Seven, 100, "A", "G");
    let outside_lookup = builder.add_variant(Chromosome::Seven, 200, "C", "T");
    let kept_occurrence = builder.add_occurrence(in_lookup, index_analysis, "het", &[("hugo_symbol", "TP53")]);
    builder.add_occurrence(outside_lookup, index_analysis, "het", &[("hugo_symbol", "BRCA2")]);
    let dataset = builder.build();

    let mut settings = minimal_settings(index_id);
    settings.simple_filter_parameter.is_lookup_filter = true;
    settings.simple_filter_parameter.lookup_gene_set = vec!["TP53".into()];

    let result = run_filter(&dataset, &settings).expect("filter should succeed");
    assert_eq!(result.kept_variant_count, 1);
    assert!(result.raw_data.analysis_specific_variants.contains_key(&kept_occurrence));
}

#[test]
fn read_depth_filter_compares_the_derived_depth_with_the_minimum() {
    let mut builder = FixtureBuilder::default();
    let (index_id, index_analysis) = builder.add_patient_with_analysis();
    let variant_id = builder.add_variant(Chromosome::Seven, 100, "A", "G");
    builder.add_occurrence(variant_id, index_analysis, "het", &[
        ("t_ref_count", "12"),
        ("t_alt_count", "8"),
    ]);
    let dataset = builder.build();

    let mut settings = minimal_settings(index_id);
    settings.simple_filter_parameter.is_read_depth_filter = true;

    settings.simple_filter_parameter.min_read_depth = Some(20);
    let result = run_filter(&dataset, &settings).expect("filter should succeed");
    assert_eq!(result.kept_variant_count, 1);

    settings.simple_filter_parameter.min_read_depth = Some(21);
    let result = run_filter(&dataset, &settings).expect("filter should succeed");
    assert_eq!(result.kept_variant_count, 0);
}
