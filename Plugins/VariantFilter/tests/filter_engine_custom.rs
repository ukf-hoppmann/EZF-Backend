mod common;

use common::{ FixtureBuilder, minimal_settings };
use VariantFilter::{
    Application::filter_engine::run_filter,
    Domain::Chromosome,
    Entities::SnvFilter::{
        CustomFilter,
        CustomFilterDataType,
        CustomFilterOperator,
        CustomFilterValue,
    },
};

fn filter(
    column: &str,
    data_type: CustomFilterDataType,
    operator: CustomFilterOperator,
    values: Vec<CustomFilterValue>
) -> CustomFilter {
    CustomFilter { filter_column: column.into(), data_type, operator, values }
}

/// Runs `filters` against a single heterozygous index variant carrying `annotations`.
fn kept(annotations: &[(&str, &str)], filters: Vec<CustomFilter>) -> usize {
    let mut builder = FixtureBuilder::default();
    let (index_id, index_analysis) = builder.add_patient_with_analysis();
    let variant_id = builder.add_variant(Chromosome::Seven, 100, "A", "G");
    builder.add_occurrence(variant_id, index_analysis, "het", annotations);
    let dataset = builder.build();

    let mut settings = minimal_settings(index_id);
    settings.custom_filters = filters;
    run_filter(&dataset, &settings).expect("filter should succeed").kept_variant_count
}

use CustomFilterDataType as Type;
use CustomFilterOperator as Op;
use CustomFilterValue as Value;

#[test]
fn integer_ordered_operators_compare_against_the_bound() {
    let score = &[("custom_score", "25")];
    assert_eq!(kept(score, vec![filter("custom_score", Type::Integer, Op::GreaterOrEqual, vec![Value::Integer(25)])]), 1);
    assert_eq!(kept(score, vec![filter("custom_score", Type::Integer, Op::GreaterThan, vec![Value::Integer(25)])]), 0);
    assert_eq!(kept(score, vec![filter("custom_score", Type::Integer, Op::LessOrEqual, vec![Value::Integer(25)])]), 1);
    assert_eq!(kept(score, vec![filter("custom_score", Type::Integer, Op::LessThan, vec![Value::Integer(25)])]), 0);
}

#[test]
fn integer_between_is_inclusive_on_both_bounds() {
    let score = &[("custom_score", "25")];
    let between = |lower, upper| {
        filter("custom_score", Type::Integer, Op::Between, vec![Value::Integer(lower), Value::Integer(upper)])
    };
    assert_eq!(kept(score, vec![between(25, 30)]), 1);
    assert_eq!(kept(score, vec![between(20, 25)]), 1);
    assert_eq!(kept(score, vec![between(26, 30)]), 0);
}

#[test]
fn integer_equals_and_in() {
    let score = &[("custom_score", " 7 ")];
    assert_eq!(kept(score, vec![filter("custom_score", Type::Integer, Op::Equals, vec![Value::Integer(7)])]), 1);
    assert_eq!(kept(score, vec![filter("custom_score", Type::Integer, Op::In, vec![Value::Integer(1), Value::Integer(7)])]), 1);
    assert_eq!(kept(score, vec![filter("custom_score", Type::Integer, Op::In, vec![Value::Integer(1), Value::Integer(2)])]), 0);
}

#[test]
fn integer_filter_excludes_a_non_integer_raw_value() {
    let score = &[("custom_score", "2.5")];
    assert_eq!(kept(score, vec![filter("custom_score", Type::Integer, Op::GreaterThan, vec![Value::Integer(0)])]), 0);
}

#[test]
fn float_filter_compares_decimal_values() {
    let frequency = &[("custom_frequency", "0.01")];
    assert_eq!(kept(frequency, vec![filter("custom_frequency", Type::Float, Op::LessThan, vec![Value::Float(0.05)])]), 1);
    assert_eq!(kept(frequency, vec![filter("custom_frequency", Type::Float, Op::GreaterThan, vec![Value::Float(0.05)])]), 0);
    assert_eq!(
        kept(frequency, vec![filter("custom_frequency", Type::Float, Op::Between, vec![Value::Float(0.0), Value::Float(0.01)])]),
        1
    );
}

#[test]
fn string_comparisons_ignore_case() {
    let consequence = &[("custom_label", "Missense")];
    assert_eq!(kept(consequence, vec![filter("custom_label", Type::String, Op::Equals, vec![Value::String("MISSENSE".into())])]), 1);
    assert_eq!(
        kept(consequence, vec![filter("custom_label", Type::String, Op::In, vec![Value::String("stop_gained".into()), Value::String("missense".into())])]),
        1
    );
    assert_eq!(kept(consequence, vec![filter("custom_label", Type::String, Op::Equals, vec![Value::String("synonymous".into())])]), 0);
}

#[test]
fn boolean_accepts_true_false_and_one_zero() {
    assert_eq!(kept(&[("custom_flag", "1")], vec![filter("custom_flag", Type::Boolean, Op::Equals, vec![Value::Boolean(true)])]), 1);
    assert_eq!(kept(&[("custom_flag", "FALSE")], vec![filter("custom_flag", Type::Boolean, Op::Equals, vec![Value::Boolean(true)])]), 0);
    assert_eq!(kept(&[("custom_flag", "false")], vec![filter("custom_flag", Type::Boolean, Op::In, vec![Value::Boolean(false)])]), 1);
    assert_eq!(kept(&[("custom_flag", "yes")], vec![filter("custom_flag", Type::Boolean, Op::Equals, vec![Value::Boolean(true)])]), 0);
}

#[test]
fn any_of_several_values_in_the_column_can_match() {
    let labels = &[("custom_label", "a"), ("custom_label", "b")];
    assert_eq!(kept(labels, vec![filter("custom_label", Type::String, Op::Equals, vec![Value::String("b".into())])]), 1);
}

#[test]
fn a_variant_without_the_column_is_excluded() {
    let mut builder = FixtureBuilder::default();
    let (index_id, index_analysis) = builder.add_patient_with_analysis();
    let with_column = builder.add_variant(Chromosome::Seven, 100, "A", "G");
    let without_column = builder.add_variant(Chromosome::Seven, 200, "C", "T");
    let kept_occurrence = builder.add_occurrence(with_column, index_analysis, "het", &[("custom_score", "5")]);
    builder.add_occurrence(without_column, index_analysis, "het", &[]);
    let dataset = builder.build();

    let mut settings = minimal_settings(index_id);
    settings.custom_filters = vec![filter("custom_score", Type::Integer, Op::GreaterOrEqual, vec![Value::Integer(0)])];
    let result = run_filter(&dataset, &settings).expect("filter should succeed");
    assert_eq!(result.kept_variant_count, 1);
    assert!(result.raw_data.analysis_specific_variants.contains_key(&kept_occurrence));
}

#[test]
fn several_custom_filters_are_combined_with_and() {
    let annotations = &[("custom_score", "25"), ("custom_label", "missense")];
    let score = filter("custom_score", Type::Integer, Op::GreaterThan, vec![Value::Integer(20)]);
    let matching_label = filter("custom_label", Type::String, Op::Equals, vec![Value::String("missense".into())]);
    let other_label = filter("custom_label", Type::String, Op::Equals, vec![Value::String("synonymous".into())]);
    assert_eq!(kept(annotations, vec![score.clone(), matching_label]), 1);
    assert_eq!(kept(annotations, vec![score, other_label]), 0);
}
