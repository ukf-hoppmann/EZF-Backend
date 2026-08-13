/// Filters out a specific form value ID from a collection of unique values.
///
/// This function removes the entry matching the given `form_value_id` from the provided
/// unique values list. If no unique values are provided, an empty vector is returned.
///
/// # Arguments
///
/// * `form_value_id` - A string slice representing the form value ID to be excluded from the result.
/// * `unique_values` - An optional vector of tuples containing string IDs and their associated JSON values.
///
/// # Returns
///
/// A vector of tuples containing the remaining unique values, excluding the entry with the specified `form_value_id`.
///
/// # Examples
///
/// ```
/// use serde_json::json;
///
/// let values = vec![
///     ("field1".to_string(), json!("value1")),
///     ("field2".to_string(), json!("value2")),
/// ];
/// let result = reduced_unique_values("field1", Some(values));
/// assert_eq!(result.len(), 1);
/// assert_eq!(result[0].0, "field2");
/// ```
pub(crate) mod BooleanValue;
pub(crate) mod DatetimeValue;
pub(crate) mod EnumValue;
pub(crate) mod FormFieldOption;
pub(crate) mod NumberValue;
pub(crate) mod TextValue;

use serde_json::Value;

pub(crate) fn reduced_owner_unique_values(
    form_value_id: &str,
    unique_values: Option<Vec<(String, Value)>>
) -> Vec<(String, Value)> {
    let mut reduced_unique_values = unique_values.unwrap_or_default();
    reduced_unique_values.retain(|(id, _value)| id.ne(form_value_id));
    reduced_unique_values
}
