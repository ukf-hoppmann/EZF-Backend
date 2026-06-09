/// Retrieves field options for a given field and form.
///
/// This asynchronous function fetches field options from the database based on the provided
/// `fieldId` and `formId`. It allows inclusion of inactive options via the `includeInactives` flag.
/// The function uses a database connector implementing the `Client` trait to execute the query.
///
/// # Arguments
/// * `fieldId` - The identifier of the field for which options are requested.
/// * `formId` - The identifier of the form associated with the field.
/// * `includeInactives` - If `true`, inactive field options are included in the result.
/// * `connector` - A reference to a database connector implementing the `Client` trait.
///
/// # Returns
/// Returns an `anyhow::Result` containing either:
/// - `Some(Vec<FieldOption>)` if field options are found.
/// - `None` if no options are found.
///
/// # Errors
/// Returns a `WeldsError` if the database query fails or if there is an error during data fetching.
///
/// # Example
/// ```rust
/// let options = GetFieldOptions(&field_id, &form_id, true, &connector).await?;
/// ```
use crate::{
    DataAccess::SqlAssets::get_query_expression,
    InternalData::{ KindOfOptionType, Scheme::FieldOptionsResultData },
};
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::fetchDataAsync;
use Entities::Data::FieldCore::{ FieldOption, OptionValues };
use Infrastructure::Datasource::QueryType;

pub(crate) async fn GetFieldOptions(
    fieldId: &str,
    formId: &str,
    connector: &dyn Client
) -> anyhow::Result<Option<Vec<FieldOption>>, WeldsError> {
    let expression = get_query_expression(QueryType::QueryFieldOptionsResultData)?;
    let valueVec = fetchDataAsync::<FieldOptionsResultData>(
        &expression,
        &[&fieldId.to_string(), &formId.to_string()],
        connector
    ).await?;
    if !valueVec.is_empty() {
        return Ok(
            Some(
                valueVec
                    .iter()
                    .map(|s| FieldOption {
                        id: Some(s.id.clone()),
                        option: s.option_name.clone(),
                        value: {
                            let option_type = s.option_name
                                .to_uppercase()
                                .parse::<KindOfOptionType>()
                                .unwrap_or(KindOfOptionType::Unknown);
                            let value = match option_type {
                                | KindOfOptionType::UNIQUE_FIELDVALUE
                                | KindOfOptionType::REQUIRED_FIELD
                                | KindOfOptionType::SINGLE_CHILD_FORMVALUE => None,
                                KindOfOptionType::CHILD_FORMVALUE_LABEL => {
                                    let value = match s.value.as_ref() {
                                        Some(s) => {
                                            let found_field_ids: Vec<_> = s.split(',').collect();
                                            Some(OptionValues {
                                                on: {
                                                    let field_ids = found_field_ids
                                                        .into_iter()
                                                        .map(|s| s.to_string())
                                                        .collect();
                                                    Some(field_ids)
                                                },
                                                ..Default::default()
                                            })
                                        }
                                        None => None,
                                    };
                                    value
                                }
                                _ => None,
                            };
                            value
                        },
                        active: {
                            let option_type = s.option_name
                                .to_uppercase()
                                .parse::<KindOfOptionType>()
                                .unwrap_or(KindOfOptionType::Unknown);
                            let value = match option_type {
                                | KindOfOptionType::UNIQUE_FIELDVALUE
                                | KindOfOptionType::REQUIRED_FIELD
                                | KindOfOptionType::SINGLE_CHILD_FORMVALUE => Some(s.active),
                                _ => None,
                            };
                            value
                        },
                    })
                    .collect::<Vec<FieldOption>>()
            )
        );
    }

    Ok(None)
}
