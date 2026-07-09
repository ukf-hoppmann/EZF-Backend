/// Query parameter handling module for REST API operations.
///
/// This module provides utilities for parsing, validating, and extracting query parameters
/// from URI strings. It includes functions for handling required and optional query values,
/// boolean parameter parsing, and table validation.
///
/// # Structures
///
/// * `QuerySearch` - A form struct for deserialization of query search parameters
///
/// # Constants
///
/// * `DEFAULT_INCLUDE_INACTIVES` - Default flag for including inactive records (false)
///
/// # Functions
///
/// * `lower_query()` - Converts a query string to lowercase
/// * `table_validation()` - Validates that the query references the supported 'patients' table
/// * `required_query_value()` - Extracts a required query parameter, returning an error if missing
/// * `optional_query_value()` - Extracts an optional query parameter
/// * `required_bool_query_value()` - Parses a required boolean query parameter
/// * `optional_bool_query_value()` - Parses an optional boolean query parameter with a default value
/// * `required_extension_value()` - Extracts a required URI extension query parameter
/// * `optional_extension_value()` - Extracts an optional URI extension query parameter
/// * `optional_extension_value_preserve_case()` - Extracts an optional URI extension parameter while preserving case sensitivity
///
/// # Errors
///
/// Functions returning `Result<T, NetworkResponse>` may fail with `BadRequest` errors
/// when required parameters are missing or fail to parse.
use crate::ApiHelper::RequestGuards::NetworkResponse::NetworkResponse;
use Common::Database::{ UriExtensionQueryKey, UriQueryKey };
use Common::Net::{ getUrlQueryValueByKey, getUrlQueryValueByKeySeperatly };
use Infrastructure::Datasource::VerifiedTables;
use schemars::JsonSchema;

#[derive(Default, rocket::form::FromForm, JsonSchema)]
pub struct QuerySearch {
    pub(crate) testparams: String,
}

pub(crate) const DEFAULT_INCLUDE_INACTIVES: bool = false;

pub(crate) fn lower_query(query: &str) -> String {
    query.to_lowercase()
}

pub(crate) fn table_validation(query: &str) -> Result<(), NetworkResponse> {
    let table_name = getUrlQueryValueByKey(query, &UriQueryKey::Table.to_string()).ok_or_else(|| {
        NetworkResponse::BadRequest("Table name is missing for this operation".to_string())
    })?;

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

pub(crate) fn required_query_value(
    uri: &str,
    key: impl ToString,
    missing_message: &str
) -> Result<String, NetworkResponse> {
    getUrlQueryValueByKey(uri, &key.to_string()).ok_or_else(||
        NetworkResponse::BadRequest(missing_message.to_string())
    )
}

pub(crate) fn optional_query_value(uri: &str, key: impl ToString) -> Option<String> {
    getUrlQueryValueByKey(uri, &key.to_string())
}

pub(crate) fn required_bool_query_value(
    uri: &str,
    key: impl ToString,
    missing_message: &str,
    invalid_message: &str
) -> Result<bool, NetworkResponse> {
    let value = required_query_value(uri, key, missing_message)?;
    value.parse::<bool>().map_err(|_| NetworkResponse::BadRequest(invalid_message.to_string()))
}

pub(crate) fn optional_bool_query_value(
    uri: &str,
    key: impl ToString,
    default: bool,
    invalid_message: &str
) -> Result<bool, NetworkResponse> {
    let value = optional_query_value(uri, key).unwrap_or_else(|| default.to_string());
    value.parse::<bool>().map_err(|_| NetworkResponse::BadRequest(invalid_message.to_string()))
}

pub(crate) fn required_extension_value(
    uri: &str,
    key: UriExtensionQueryKey,
    missing_message: &str
) -> Result<String, NetworkResponse> {
    required_query_value(uri, key, missing_message)
}

pub(crate) fn optional_extension_value(uri: &str, key: UriExtensionQueryKey) -> Option<String> {
    optional_query_value(uri, key)
}

pub(crate) fn optional_extension_value_preserve_case(
    query: &str,
    key: UriExtensionQueryKey
) -> Option<String> {
    getUrlQueryValueByKeySeperatly(query, &key.to_string())
}
