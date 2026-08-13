/// Retrieves unique field values from the database and converts them to the appropriate JSON value type.
///
/// This function queries the database for unique values of a specific field and transforms them
/// based on their declared field type (e.g., string, integer, boolean, date, etc.).
/// Null values are filtered out from the result.
///
/// # Arguments
///
/// * `expression` - The SQL query expression to execute
/// * `form_id` - The ID of the form containing the field
/// * `field_id` - The ID of the field to retrieve unique values for
/// * `unique_field_option_name` - The name of the unique field option
/// * `connector` - A reference to the database client for executing queries
///
/// # Returns
///
/// * `Ok(Some(Vec<Value>))` - A vector of unique values converted to their appropriate JSON types, if any non-null values exist
/// * `Ok(None)` - If no unique values are found or all values are null
/// * `Err(WeldsError)` - If the database query fails or value type parsing fails
///
/// # Errors
///
/// Returns a `WeldsError::RowNowFound` if:
/// - The field type cannot be parsed
/// - A value cannot be parsed into its declared type (e.g., invalid integer format)
/// - Date/DateTime parsing fails (in which case the value is treated as null instead)
use crate::InternalData::{ KindOfFieldType, Scheme::UniqueFieldValuesOption };
use serde_json::Value;
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::fetchDataAsync;

pub(crate) async fn GetUniqueFieldValues(
    sql_expression: &str,
    form_id: &str,
    field_id: &str,
    unique_field_option_name: &str,
    connector: &dyn Client
) -> anyhow::Result<Option<Vec<(String, Value)>>, WeldsError> {
    let valueVec = fetchDataAsync::<UniqueFieldValuesOption>(
        sql_expression,
        &[&form_id.to_string(), &field_id.to_string(), &unique_field_option_name.to_string()],
        connector
    ).await?;

    let mut result = None;
    if !valueVec.is_empty() {
        let mut unique_values = Vec::default();
        for field_result in &valueVec {
            let field_type = field_result.fieldType
                .to_uppercase()
                .parse::<KindOfFieldType>()
                .map_err(|_| WeldsError::InsertFailed("Wrong field type".into()))?;

            let v = match field_type {
                KindOfFieldType::Unknown | KindOfFieldType::FORM => {
                    (String::default(), Value::Null)
                }
                KindOfFieldType::ENUM => {
                    (
                        field_result.formValueId.clone(),
                        Value::String(field_result.uniqueValue.clone()),
                    )
                }
                KindOfFieldType::STR => {
                    (
                        field_result.formValueId.clone(),
                        Value::String(field_result.uniqueValue.clone()),
                    )
                }
                KindOfFieldType::BOOL => {
                    (
                        field_result.formValueId.clone(),
                        Value::Bool(
                            field_result.uniqueValue
                                .parse::<bool>()
                                .map_err(|_|
                                    WeldsError::InsertFailed("Wrong value type for boolean".into())
                                )?
                        ),
                    )
                }
                KindOfFieldType::INTEGER => {
                    (
                        field_result.formValueId.clone(),
                        Value::from(
                            field_result.uniqueValue
                                .parse::<i64>()
                                .map_err(|_|
                                    WeldsError::InsertFailed("Wrong value type for integer".into())
                                )?
                        ),
                    )
                }
                KindOfFieldType::FLOAT => {
                    (
                        field_result.formValueId.clone(),
                        Value::from(
                            field_result.uniqueValue
                                .parse::<f64>()
                                .map_err(|_|
                                    WeldsError::InsertFailed("Wrong value type for float".into())
                                )?
                        ),
                    )
                }
                KindOfFieldType::DATE => {
                    (
                        field_result.formValueId.clone(),
                        if
                            let Ok(date_time) = chrono::NaiveDateTime::parse_from_str(
                                field_result.uniqueValue.as_str(),
                                "%Y-%m-%d %H:%M:%S"
                            )
                        {
                            Value::from(date_time.date().to_string())
                        } else {
                            Value::Null
                        },
                    )
                }
                KindOfFieldType::DATETIME => {
                    (
                        field_result.formValueId.clone(),
                        if
                            let Ok(date_time) = chrono::NaiveDateTime::parse_from_str(
                                field_result.uniqueValue.as_str(),
                                "%Y-%m-%d"
                            )
                        {
                            Value::from(date_time.to_string())
                        } else {
                            Value::Null
                        },
                    )
                }
            };

            if !v.1.is_null() {
                unique_values.push(v);
            }
        }

        if !unique_values.is_empty() {
            result = Some(unique_values);
        }
    }

    Ok(result)
}
