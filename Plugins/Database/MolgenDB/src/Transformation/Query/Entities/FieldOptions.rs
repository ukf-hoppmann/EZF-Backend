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
    DataAccess::SqlScripts::GetQueryExpression,
    InternalData::Scheme::{FieldOptionsByFieldIdResultData, FieldOptionsByFormIdResultData},
};
use welds::{Client, WeldsError};
use Common::Database::MsSqlWorker::fetchDataAsync;
use Entities::Data::FieldCore::FieldOption;
use Infrastructure::Datasource::QueryType;

pub(crate) async fn GetFieldOptionsByFieldId(
    fieldId: &String,
    formId: &String,
    includeInactives: bool,
    connector: &dyn Client,
) -> anyhow::Result<Option<Vec<FieldOption>>, WeldsError> {
    let expression =
        GetQueryExpression(&QueryType::QueryFieldOptionsByFieldIdResultData.to_string()).unwrap();
    let valueVec = fetchDataAsync::<FieldOptionsByFieldIdResultData>(
        &expression,
        &[&includeInactives, fieldId, formId],
        connector,
    )
    .await?;
    if !valueVec.is_empty() {
        return Ok(Some(
            valueVec
                .iter()
                .map(|s| FieldOption {
                    id: Some(s.id.clone()),
                    fieldId: Some(s.field_id.clone()),
                    option: s.option_name.clone(),
                    active: Some(s.active),
                })
                .collect::<Vec<FieldOption>>(),
        ));
    }

    Ok(None)
}

pub(crate) async fn GetFieldOptionsByFormId(
    formId: &String,
    includeInactives: bool,
    connector: &dyn Client,
) -> anyhow::Result<Option<Vec<FieldOption>>, WeldsError> {
    let expression =
        GetQueryExpression(&QueryType::QueryFieldOptionsByFormIdResultData.to_string()).unwrap();
    let valueVec = fetchDataAsync::<FieldOptionsByFormIdResultData>(
        &expression,
        &[&includeInactives, formId],
        connector,
    )
    .await?;
    if !valueVec.is_empty() {
        return Ok(Some(
            valueVec
                .iter()
                .map(|s| FieldOption {
                    id: Some(s.id.clone()),
                    fieldId: Some(s.field_id.clone()),
                    option: s.option_name.clone(),
                    active: Some(s.active),
                })
                .collect::<Vec<FieldOption>>(),
        ));
    }

    Ok(None)
}
