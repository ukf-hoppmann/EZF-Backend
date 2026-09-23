//! Custom filters: parse the annotation's raw value per `CustomFilterDataType`, translate the
//! wire operator/values into a typed `comparators` operation, and compare.
//! `Application/filter_settings.rs` already validated operator/value-count/data-type
//! consistency; a combination that still does not fit simply does not match.
use crate::{
    Domain::annotation::AnnotationValuesByName,
    Entities::SnvFilter::{
        CustomFilter,
        CustomFilterDataType,
        CustomFilterOperator,
        CustomFilterValue,
    },
};
use super::comparators::{ BoolOp, NumberOp, TextOp, compare_bool, compare_number, compare_text };

pub(super) fn passes_custom_filters(
    annotations: &AnnotationValuesByName,
    filters: &[CustomFilter]
) -> bool {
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
        CustomFilterDataType::Integer =>
            match (trimmed.parse::<i64>(), number_op(filter, as_i64)) {
                (Ok(actual), Some(op)) => compare_number(actual, &op),
                _ => false,
            }
        CustomFilterDataType::Float =>
            match (trimmed.parse::<f64>(), number_op(filter, as_f64)) {
                (Ok(actual), Some(op)) => compare_number(actual, &op),
                _ => false,
            }
        CustomFilterDataType::Boolean =>
            match (parse_bool(trimmed), bool_op(filter)) {
                (Some(actual), Some(op)) => compare_bool(actual, &op),
                _ => false,
            }
        CustomFilterDataType::String => text_op(filter).is_some_and(|op| compare_text(trimmed, &op)),
    }
}

fn number_op<T>(
    filter: &CustomFilter,
    convert: fn(&CustomFilterValue) -> Option<T>
) -> Option<NumberOp<T>> {
    let values = filter.values.as_slice();
    Some(match filter.operator {
        CustomFilterOperator::Equals => NumberOp::Eq(single(values, convert)?),
        CustomFilterOperator::In => NumberOp::In(values.iter().filter_map(convert).collect()),
        CustomFilterOperator::GreaterThan => NumberOp::Gt(single(values, convert)?),
        CustomFilterOperator::GreaterOrEqual => NumberOp::Ge(single(values, convert)?),
        CustomFilterOperator::LessThan => NumberOp::Lt(single(values, convert)?),
        CustomFilterOperator::LessOrEqual => NumberOp::Le(single(values, convert)?),
        CustomFilterOperator::Between =>
            match values {
                [lower, upper] => NumberOp::Between(convert(lower)?, convert(upper)?),
                _ => {
                    return None;
                }
            }
    })
}

fn bool_op(filter: &CustomFilter) -> Option<BoolOp> {
    let values = filter.values.as_slice();
    match filter.operator {
        CustomFilterOperator::Equals => Some(BoolOp::Eq(single(values, as_bool)?)),
        CustomFilterOperator::In => Some(BoolOp::In(values.iter().filter_map(as_bool).collect())),
        _ => None,
    }
}

fn text_op(filter: &CustomFilter) -> Option<TextOp<'_>> {
    let values = filter.values.as_slice();
    match filter.operator {
        CustomFilterOperator::Equals => Some(TextOp::Eq(single(values, as_str)?)),
        CustomFilterOperator::In => Some(TextOp::In(values.iter().filter_map(as_str).collect())),
        _ => None,
    }
}

fn single<'a, T>(
    values: &'a [CustomFilterValue],
    convert: fn(&'a CustomFilterValue) -> Option<T>
) -> Option<T> {
    match values {
        [value] => convert(value),
        _ => None,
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

fn parse_bool(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "true" | "1" => Some(true),
        "false" | "0" => Some(false),
        _ => None,
    }
}
