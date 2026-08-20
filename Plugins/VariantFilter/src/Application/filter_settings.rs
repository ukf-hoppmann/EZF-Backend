/// Structural validation for the `FilterSettings` REST contract (`EZF-EFI-T-007`).
///
/// This is deliberately placed in `Application`, not `Domain`: it operates directly on the
/// `Entities::Data::SnvFilter` wire DTOs, and `Domain/` must not import `Entities`
/// (`ARCH-PLUG-005` in `.harness/project-rules.md`). It mirrors the existing precedent in
/// `Application/load.rs`, where `SnvLoadError` validates `Entities::Data::SnvLoad` types
/// directly for the same reason.
///
/// # Scope
///
/// Validates only what can be decided from the settings payload itself:
/// - `max_frequency` lies in the inclusive `0.0..=1.0` range.
/// - Every `CustomFilter` has an operator/value-count/value-type combination that matches its
///   declared `data_type` and `operator` (see `docs/guides/variant-filter-contract.md`).
/// - Every `CustomFilter::filter_column` is a member of the backend-supplied known-column list.
///
/// Validation that requires the loaded patient cache (parent UUIDs must name loaded patients;
/// selecting the index as a parent or the same patient twice is tolerated but semantically
/// invalid) is out of scope here and belongs to the filter engine (`EZF-EFI-T-008`), which has
/// access to the cache.
use crate::Entities::SnvFilter::{
    CustomFilter,
    CustomFilterDataType,
    CustomFilterOperator,
    CustomFilterValue,
    FilterSettings,
};
use std::collections::BTreeSet;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum FilterSettingsError {
    MaxFrequencyOutOfRange {
        value: f64,
    },
    EqualsRequiresExactlyOneValue {
        column: String,
        actual: usize,
    },
    InRequiresAtLeastOneValue {
        column: String,
    },
    OrderedOperatorRequiresExactlyOneValue {
        column: String,
        actual: usize,
    },
    OrderedOperatorRequiresNumericType {
        column: String,
        data_type: CustomFilterDataType,
    },
    BetweenRequiresExactlyTwoValues {
        column: String,
        actual: usize,
    },
    BetweenBoundsInverted {
        column: String,
        lower: f64,
        upper: f64,
    },
    BooleanOnlyAllowsEqualsOrIn {
        column: String,
        operator: CustomFilterOperator,
    },
    ValueTypeMismatch {
        column: String,
        expected: CustomFilterDataType,
        index: usize,
    },
    UnknownColumn {
        column: String,
    },
}

impl fmt::Display for FilterSettingsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MaxFrequencyOutOfRange { value } =>
                write!(formatter, "maxFrequency {value} is outside the inclusive range 0.0..=1.0"),
            Self::EqualsRequiresExactlyOneValue { column, actual } =>
                write!(
                    formatter,
                    "custom filter on '{column}' uses 'equals' and requires exactly one value, found {actual}"
                ),
            Self::InRequiresAtLeastOneValue { column } =>
                write!(
                    formatter,
                    "custom filter on '{column}' uses 'in' and requires at least one value"
                ),
            Self::OrderedOperatorRequiresExactlyOneValue { column, actual } =>
                write!(
                    formatter,
                    "custom filter on '{column}' uses an ordered numeric operator and requires exactly one value, found {actual}"
                ),
            Self::OrderedOperatorRequiresNumericType { column, data_type } =>
                write!(
                    formatter,
                    "custom filter on '{column}' uses an ordered numeric operator, which requires an Integer or Float data type, found {data_type:?}"
                ),
            Self::BetweenRequiresExactlyTwoValues { column, actual } =>
                write!(
                    formatter,
                    "custom filter on '{column}' uses 'between' and requires exactly two values, found {actual}"
                ),
            Self::BetweenBoundsInverted { column, lower, upper } =>
                write!(
                    formatter,
                    "custom filter on '{column}' uses 'between' with lower bound {lower} greater than upper bound {upper}"
                ),
            Self::BooleanOnlyAllowsEqualsOrIn { column, operator } =>
                write!(
                    formatter,
                    "custom filter on '{column}' has data type Boolean, which only allows 'equals' or 'in', found {operator:?}"
                ),
            Self::ValueTypeMismatch { column, expected, index } =>
                write!(
                    formatter,
                    "custom filter on '{column}' declares data type {expected:?}, but value at index {index} does not match it"
                ),
            Self::UnknownColumn { column } =>
                write!(formatter, "custom filter references unknown column '{column}'"),
        }
    }
}

impl std::error::Error for FilterSettingsError {}

/// Validates a complete `FilterSettings` payload. `known_columns` is the backend-supplied list
/// of columns the UI was allowed to choose from; every `CustomFilter::filter_column` must be a
/// member of it.
pub fn validate_filter_settings(
    settings: &FilterSettings,
    known_columns: &BTreeSet<String>
) -> Result<(), FilterSettingsError> {
    if let Some(max_frequency) = settings.simple_filter_parameter.max_frequency {
        if !(0.0..=1.0).contains(&max_frequency) {
            return Err(FilterSettingsError::MaxFrequencyOutOfRange { value: max_frequency });
        }
    }

    for custom_filter in &settings.custom_filters {
        validate_custom_filter(custom_filter, known_columns)?;
    }

    Ok(())
}

fn validate_custom_filter(
    filter: &CustomFilter,
    known_columns: &BTreeSet<String>
) -> Result<(), FilterSettingsError> {
    if !known_columns.contains(&filter.filter_column) {
        return Err(FilterSettingsError::UnknownColumn { column: filter.filter_column.clone() });
    }

    for (index, value) in filter.values.iter().enumerate() {
        if !value_matches_data_type(value, filter.data_type) {
            return Err(FilterSettingsError::ValueTypeMismatch {
                column: filter.filter_column.clone(),
                expected: filter.data_type,
                index,
            });
        }
    }

    if filter.data_type == CustomFilterDataType::Boolean {
        match filter.operator {
            CustomFilterOperator::Equals | CustomFilterOperator::In => {}
            _ => {
                return Err(FilterSettingsError::BooleanOnlyAllowsEqualsOrIn {
                    column: filter.filter_column.clone(),
                    operator: filter.operator,
                });
            }
        }
    }

    let is_numeric_type = matches!(
        filter.data_type,
        CustomFilterDataType::Integer | CustomFilterDataType::Float
    );

    match filter.operator {
        CustomFilterOperator::Equals => {
            if filter.values.len() != 1 {
                return Err(FilterSettingsError::EqualsRequiresExactlyOneValue {
                    column: filter.filter_column.clone(),
                    actual: filter.values.len(),
                });
            }
        }
        CustomFilterOperator::In => {
            if filter.values.is_empty() {
                return Err(FilterSettingsError::InRequiresAtLeastOneValue {
                    column: filter.filter_column.clone(),
                });
            }
        }
        | CustomFilterOperator::GreaterThan
        | CustomFilterOperator::GreaterOrEqual
        | CustomFilterOperator::LessThan
        | CustomFilterOperator::LessOrEqual => {
            if !is_numeric_type {
                return Err(FilterSettingsError::OrderedOperatorRequiresNumericType {
                    column: filter.filter_column.clone(),
                    data_type: filter.data_type,
                });
            }
            if filter.values.len() != 1 {
                return Err(FilterSettingsError::OrderedOperatorRequiresExactlyOneValue {
                    column: filter.filter_column.clone(),
                    actual: filter.values.len(),
                });
            }
        }
        CustomFilterOperator::Between => {
            if !is_numeric_type {
                return Err(FilterSettingsError::OrderedOperatorRequiresNumericType {
                    column: filter.filter_column.clone(),
                    data_type: filter.data_type,
                });
            }
            if filter.values.len() != 2 {
                return Err(FilterSettingsError::BetweenRequiresExactlyTwoValues {
                    column: filter.filter_column.clone(),
                    actual: filter.values.len(),
                });
            }
            let lower = numeric_value(&filter.values[0]);
            let upper = numeric_value(&filter.values[1]);
            if let (Some(lower), Some(upper)) = (lower, upper) {
                if lower > upper {
                    return Err(FilterSettingsError::BetweenBoundsInverted {
                        column: filter.filter_column.clone(),
                        lower,
                        upper,
                    });
                }
            }
        }
    }

    Ok(())
}

fn value_matches_data_type(value: &CustomFilterValue, data_type: CustomFilterDataType) -> bool {
    matches!(
        (value, data_type),
        (CustomFilterValue::Integer(_), CustomFilterDataType::Integer) |
            (CustomFilterValue::Float(_), CustomFilterDataType::Float) |
            (CustomFilterValue::String(_), CustomFilterDataType::String) |
            (CustomFilterValue::Boolean(_), CustomFilterDataType::Boolean)
    )
}

fn numeric_value(value: &CustomFilterValue) -> Option<f64> {
    match value {
        CustomFilterValue::Integer(integer) => Some(*integer as f64),
        CustomFilterValue::Float(float) => Some(*float),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Entities::SnvFilter::{
        ComplexFilterParameter,
        ModeOfInheritance,
        SimpleFilterParameter,
    };
    use uuid::Uuid;

    fn base_settings() -> FilterSettings {
        FilterSettings {
            index_uuid: Uuid::new_v4(),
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

    fn known_columns() -> BTreeSet<String> {
        BTreeSet::from(["read_depth".to_string(), "is_hotspot".to_string()])
    }

    #[test]
    fn accepts_minimal_settings() {
        assert_eq!(validate_filter_settings(&base_settings(), &known_columns()), Ok(()));
    }

    #[test]
    fn rejects_max_frequency_above_range() {
        let mut settings = base_settings();
        settings.simple_filter_parameter.max_frequency = Some(1.5);
        assert_eq!(
            validate_filter_settings(&settings, &known_columns()),
            Err(FilterSettingsError::MaxFrequencyOutOfRange { value: 1.5 })
        );
    }

    #[test]
    fn rejects_max_frequency_below_range() {
        let mut settings = base_settings();
        settings.simple_filter_parameter.max_frequency = Some(-0.1);
        assert_eq!(
            validate_filter_settings(&settings, &known_columns()),
            Err(FilterSettingsError::MaxFrequencyOutOfRange { value: -0.1 })
        );
    }

    #[test]
    fn accepts_max_frequency_boundaries() {
        let mut settings = base_settings();
        settings.simple_filter_parameter.max_frequency = Some(0.0);
        assert_eq!(validate_filter_settings(&settings, &known_columns()), Ok(()));
        settings.simple_filter_parameter.max_frequency = Some(1.0);
        assert_eq!(validate_filter_settings(&settings, &known_columns()), Ok(()));
    }

    #[test]
    fn rejects_unknown_custom_filter_column() {
        let mut settings = base_settings();
        settings.custom_filters.push(CustomFilter {
            filter_column: "not_a_column".into(),
            data_type: CustomFilterDataType::Integer,
            operator: CustomFilterOperator::Equals,
            values: vec![CustomFilterValue::Integer(5)],
        });
        assert_eq!(
            validate_filter_settings(&settings, &known_columns()),
            Err(FilterSettingsError::UnknownColumn { column: "not_a_column".into() })
        );
    }

    #[test]
    fn rejects_equals_with_multiple_values() {
        let mut settings = base_settings();
        settings.custom_filters.push(CustomFilter {
            filter_column: "read_depth".into(),
            data_type: CustomFilterDataType::Integer,
            operator: CustomFilterOperator::Equals,
            values: vec![CustomFilterValue::Integer(5), CustomFilterValue::Integer(6)],
        });
        assert_eq!(
            validate_filter_settings(&settings, &known_columns()),
            Err(FilterSettingsError::EqualsRequiresExactlyOneValue {
                column: "read_depth".into(),
                actual: 2,
            })
        );
    }

    #[test]
    fn rejects_in_with_no_values() {
        let mut settings = base_settings();
        settings.custom_filters.push(CustomFilter {
            filter_column: "read_depth".into(),
            data_type: CustomFilterDataType::Integer,
            operator: CustomFilterOperator::In,
            values: vec![],
        });
        assert_eq!(
            validate_filter_settings(&settings, &known_columns()),
            Err(FilterSettingsError::InRequiresAtLeastOneValue { column: "read_depth".into() })
        );
    }

    #[test]
    fn rejects_ordered_operator_on_non_numeric_type() {
        let mut settings = base_settings();
        settings.custom_filters.push(CustomFilter {
            filter_column: "read_depth".into(),
            data_type: CustomFilterDataType::String,
            operator: CustomFilterOperator::GreaterThan,
            values: vec![CustomFilterValue::String("5".into())],
        });
        assert_eq!(
            validate_filter_settings(&settings, &known_columns()),
            Err(FilterSettingsError::OrderedOperatorRequiresNumericType {
                column: "read_depth".into(),
                data_type: CustomFilterDataType::String,
            })
        );
    }

    #[test]
    fn rejects_ordered_operator_with_wrong_value_count() {
        let mut settings = base_settings();
        settings.custom_filters.push(CustomFilter {
            filter_column: "read_depth".into(),
            data_type: CustomFilterDataType::Integer,
            operator: CustomFilterOperator::LessOrEqual,
            values: vec![CustomFilterValue::Integer(1), CustomFilterValue::Integer(2)],
        });
        assert_eq!(
            validate_filter_settings(&settings, &known_columns()),
            Err(FilterSettingsError::OrderedOperatorRequiresExactlyOneValue {
                column: "read_depth".into(),
                actual: 2,
            })
        );
    }

    #[test]
    fn rejects_between_with_wrong_value_count() {
        let mut settings = base_settings();
        settings.custom_filters.push(CustomFilter {
            filter_column: "read_depth".into(),
            data_type: CustomFilterDataType::Integer,
            operator: CustomFilterOperator::Between,
            values: vec![CustomFilterValue::Integer(1)],
        });
        assert_eq!(
            validate_filter_settings(&settings, &known_columns()),
            Err(FilterSettingsError::BetweenRequiresExactlyTwoValues {
                column: "read_depth".into(),
                actual: 1,
            })
        );
    }

    #[test]
    fn rejects_between_with_inverted_bounds() {
        let mut settings = base_settings();
        settings.custom_filters.push(CustomFilter {
            filter_column: "read_depth".into(),
            data_type: CustomFilterDataType::Integer,
            operator: CustomFilterOperator::Between,
            values: vec![CustomFilterValue::Integer(10), CustomFilterValue::Integer(1)],
        });
        assert_eq!(
            validate_filter_settings(&settings, &known_columns()),
            Err(FilterSettingsError::BetweenBoundsInverted {
                column: "read_depth".into(),
                lower: 10.0,
                upper: 1.0,
            })
        );
    }

    #[test]
    fn accepts_between_with_equal_bounds() {
        let mut settings = base_settings();
        settings.custom_filters.push(CustomFilter {
            filter_column: "read_depth".into(),
            data_type: CustomFilterDataType::Integer,
            operator: CustomFilterOperator::Between,
            values: vec![CustomFilterValue::Integer(5), CustomFilterValue::Integer(5)],
        });
        assert_eq!(validate_filter_settings(&settings, &known_columns()), Ok(()));
    }

    #[test]
    fn rejects_boolean_with_ordered_operator() {
        let mut settings = base_settings();
        settings.custom_filters.push(CustomFilter {
            filter_column: "is_hotspot".into(),
            data_type: CustomFilterDataType::Boolean,
            operator: CustomFilterOperator::GreaterThan,
            values: vec![CustomFilterValue::Boolean(true)],
        });
        assert_eq!(
            validate_filter_settings(&settings, &known_columns()),
            Err(FilterSettingsError::BooleanOnlyAllowsEqualsOrIn {
                column: "is_hotspot".into(),
                operator: CustomFilterOperator::GreaterThan,
            })
        );
    }

    #[test]
    fn accepts_boolean_with_equals() {
        let mut settings = base_settings();
        settings.custom_filters.push(CustomFilter {
            filter_column: "is_hotspot".into(),
            data_type: CustomFilterDataType::Boolean,
            operator: CustomFilterOperator::Equals,
            values: vec![CustomFilterValue::Boolean(true)],
        });
        assert_eq!(validate_filter_settings(&settings, &known_columns()), Ok(()));
    }

    #[test]
    fn rejects_value_type_mismatch() {
        let mut settings = base_settings();
        settings.custom_filters.push(CustomFilter {
            filter_column: "read_depth".into(),
            data_type: CustomFilterDataType::Integer,
            operator: CustomFilterOperator::Equals,
            values: vec![CustomFilterValue::String("not a number".into())],
        });
        assert_eq!(
            validate_filter_settings(&settings, &known_columns()),
            Err(FilterSettingsError::ValueTypeMismatch {
                column: "read_depth".into(),
                expected: CustomFilterDataType::Integer,
                index: 0,
            })
        );
    }
}
