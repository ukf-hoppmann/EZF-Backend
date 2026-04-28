/// Asynchronously retrieves the enum options for a given field and form from the database.
///
/// # Arguments
///
/// * `fieldId` - A reference to the field identifier as a `String`.
/// * `formId` - A reference to the form identifier as a `String`.
/// * `connector` - A reference to a database client implementing the `Client` trait.
///
/// # Returns
///
/// Returns a `Result` containing an `Option` with a vector of `EnumOption` if successful,
/// or a `WeldsError` if an error occurs during the database operation. If no enum options
/// are found, returns `Ok(None)`.
///
/// # Errors
///
/// Returns an error if the query expression cannot be retrieved or if the database fetch fails.
///
/// # Example
///
/// ```rust
/// let options = GetEnumOptions(&field_id, &form_id, connector).await?;
/// if let Some(enum_options) = options {
///     // Process enum options
/// }
/// ```
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    InternalData::Scheme::EnumOptionsResultData,
};
use welds::{ Client, WeldsError };
use Common::Database::MsSqlWorker::fetchDataAsync;
use Entities::Data::FieldCore::EnumOption;
use Infrastructure::Datasource::QueryType;

pub(crate) async fn GetEnumOptions(
    fieldId: &str,
    formId: &str,
    includeInactives: bool,
    connector: &dyn Client
) -> anyhow::Result<Option<Vec<EnumOption>>, WeldsError> {
    let expression = GetQueryExpression(
        &QueryType::QueryEnumOptionsResultData.to_string()
    ).unwrap();
    let valueVec = fetchDataAsync::<EnumOptionsResultData>(
        &expression,
        &[&includeInactives, &fieldId.to_string(), &formId.to_string()],
        connector
    ).await?;
    if !valueVec.is_empty() {
        return Ok(
            Some(
                valueVec
                    .iter()
                    .map(|s| EnumOption {
                        id: Some(s.id.clone()),
                        option: s.enum_option.clone(),
                        position: Some(s.position),
                        active: Some(s.active),
                    })
                    .collect::<Vec<EnumOption>>()
            )
        );
    }

    Ok(None)
}
