/// Provides utilities for parsing and extracting values from URL query strings.
///
/// This module contains functions for retrieving URL-decoded query parameters
/// with case-insensitive key matching. Both snake_case and camelCase variants
/// are provided for compatibility with different code styles.
pub mod BlockingSecureHttp;
pub mod NonBlockingSecureHttp;

use serde::Deserialize;
use http::StatusCode;

pub const JSON_HEADER: &str = "Content-Type: application/json";
pub const FORM_HEADER: &str = "Content-Type: application/x-www-form-urlencoded";

pub const AUTHORIZATION_BASIC_HEADER: &str = "Authorization: Basic {}";
pub const AUTHORIZATION_BEARER_HEADER: &str = "Authorization: Bearer {}";

#[derive(Default, Debug, Clone, Deserialize)]
pub struct Proxy {
    pub url: String,
}

#[derive(Debug, Clone)]
pub struct SecureHttpResponse {
    pub result: String,
    pub header: String,
    pub httpresultline: String,
    pub httpstatuscode: StatusCode,
    pub issuccessstatuscode: bool,
}

impl Default for SecureHttpResponse {
    fn default() -> Self {
        Self::new()
    }
}

impl SecureHttpResponse {
    pub fn new() -> Self {
        Self {
            result: String::new(),
            header: String::new(),
            httpresultline: String::new(),
            httpstatuscode: StatusCode::NOT_FOUND,
            issuccessstatuscode: false,
        }
    }
}

/// Retrieves and URL-decodes the value associated with a key from a URL query string.
///
/// The lookup is case-insensitive and keeps values containing `=` intact.
pub fn get_url_query_value_by_key(query: &str, key: &str) -> Option<String> {
    form_urlencoded
        ::parse(query.as_bytes())
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v.into_owned())
}

/// Compatibility wrapper for existing camelCase call sites.
pub fn getUrlQueryValueByKey(query: &str, key: &str) -> Option<String> {
    get_url_query_value_by_key(query, key)
}

/// Like `get_url_query_value_by_key`, but without lowercasing or pre-normalising the full query.
///
/// This is useful for values where case or encoded separators are meaningful.
pub fn get_url_query_value_by_key_separately(query: &str, key: &str) -> Option<String> {
    get_url_query_value_by_key(query, key)
}

/// Compatibility wrapper for existing camelCase call sites.
pub fn getUrlQueryValueByKeySeperatly(query: &str, key: &str) -> Option<String> {
    get_url_query_value_by_key_separately(query, key)
}
