use VariantFilter::Application::filter_engine::comparators::{
    BoolOp,
    NumberOp,
    TextOp,
    compare_bool,
    compare_number,
    compare_text,
    is_one_of,
    list_intersects_text,
};

#[test]
fn number_equality_operators() {
    assert!(compare_number(5, &NumberOp::Eq(5)));
    assert!(!compare_number(5, &NumberOp::Eq(6)));
    assert!(compare_number(5, &NumberOp::Ne(6)));
    assert!(!compare_number(5, &NumberOp::Ne(5)));
}

#[test]
fn number_ordered_operators_respect_the_boundary() {
    assert!(compare_number(5, &NumberOp::Ge(5)));
    assert!(!compare_number(5, &NumberOp::Gt(5)));
    assert!(compare_number(5, &NumberOp::Le(5)));
    assert!(!compare_number(5, &NumberOp::Lt(5)));
    assert!(compare_number(4, &NumberOp::Lt(5)));
    assert!(compare_number(6, &NumberOp::Gt(5)));
}

#[test]
fn number_between_is_inclusive() {
    let op = NumberOp::Between(1.5, 2.5);
    assert!(compare_number(1.5, &op));
    assert!(compare_number(2.0, &op));
    assert!(compare_number(2.5, &op));
    assert!(!compare_number(2.6, &op));
    assert!(!compare_number(1.4, &op));
}

#[test]
fn number_in_matches_any_listed_value() {
    assert!(compare_number(3, &NumberOp::In(vec![1, 3])));
    assert!(!compare_number(2, &NumberOp::In(vec![1, 3])));
    assert!(!compare_number(2, &NumberOp::In(vec![])));
}

#[test]
fn large_integers_keep_their_precision() {
    let large = 9_007_199_254_740_993_i64; // 2^53 + 1, not representable as f64
    assert!(!compare_number(large, &NumberOp::Eq(large - 1)));
}

#[test]
fn text_operators_ignore_case() {
    assert!(compare_text("BRCA1", &TextOp::Eq("brca1")));
    assert!(!compare_text("BRCA1", &TextOp::Eq("BRCA2")));
    assert!(compare_text("BRCA1", &TextOp::Ne("BRCA2")));
    assert!(!compare_text("BRCA1", &TextOp::Ne("brca1")));
    assert!(compare_text("tp53", &TextOp::In(vec!["BRCA1", "TP53"])));
    assert!(!compare_text("tp53", &TextOp::In(vec!["BRCA1"])));
}

#[test]
fn bool_operators() {
    assert!(compare_bool(true, &BoolOp::Eq(true)));
    assert!(!compare_bool(true, &BoolOp::Eq(false)));
    assert!(compare_bool(true, &BoolOp::Ne(false)));
    assert!(compare_bool(false, &BoolOp::In(vec![false])));
    assert!(!compare_bool(true, &BoolOp::In(vec![false])));
}

#[test]
fn list_intersection_ignores_case_and_needs_one_shared_entry() {
    let genes = vec!["BRCA1".to_owned(), "TP53".to_owned()];
    assert!(list_intersects_text(&genes, &["tp53".to_owned()]));
    assert!(!list_intersects_text(&genes, &["BRCA2".to_owned()]));
    assert!(!list_intersects_text(&[], &["BRCA1".to_owned()]));
    assert!(!list_intersects_text(&genes, &[]));
}

#[test]
fn is_one_of_checks_membership() {
    assert!(is_one_of(&"high", &["high", "med"]));
    assert!(!is_one_of(&"low", &["high", "med"]));
}
