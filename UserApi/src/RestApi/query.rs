/// Represents query parameters accepted by the search endpoint.
///
/// # Fields
/// - `testparams`: Raw query string parameter payload used by the API route.
///
/// This type derives:
/// - `Default` for convenient initialization,
/// - `FromForm` for Rocket form/query parsing,
/// - `JsonSchema` for schema generation.
use crate::ApiHelper::RequestGuards::NetworkResponse::NetworkResponse;
use Common::Database::UriQueryKey;
use Common::Net::get_url_query_value_by_key;
use Infrastructure::Datasource::VerifiedTables;
use schemars::JsonSchema;

#[derive(Default, rocket::form::FromForm, JsonSchema)]
pub struct QuerySearch {
    pub(crate) testparams: String,
}

pub(crate) fn table_validation(query: &str) -> Result<(), NetworkResponse> {
    let table_name = get_url_query_value_by_key(query, &UriQueryKey::Table.to_string()).ok_or_else(
        || { NetworkResponse::BadRequest("Table name is missing for this operation".to_string()) }
    )?;

    match table_name.to_uppercase().parse::<VerifiedTables>() {
        Ok(VerifiedTables::PATIENTS) => Ok(()),
        _ =>
            Err(
                NetworkResponse::BadRequest(
                    "'patients' table only is supported for this operation".to_string()
                )
            ),
    }
}
