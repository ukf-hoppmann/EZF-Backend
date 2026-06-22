pub(crate) mod BooleanValue;
pub(crate) mod DatetimeValue;
pub(crate) mod EnumValue;
pub(crate) mod FormFieldOption;
pub(crate) mod NumberValue;
pub(crate) mod TextValue;

use serde_json::Value;

pub(crate) fn reduced_unique_values(
    form_value_id: &str,
    unique_values: Option<&Vec<(String, Value)>>
) -> Vec<(String, Value)> {
    let mut reduced_unique_value = match unique_values {
        Some(tmp_vector) => tmp_vector.clone(),
        None => Vec::default(),
    };

    let found = reduced_unique_value
        .iter_mut()
        .enumerate()
        .find(|s| { s.1.0.eq(&form_value_id) });

    if found.is_some() {
        let index = found.as_ref().unwrap().0;
        reduced_unique_value.remove(index);
    }

    reduced_unique_value
}
