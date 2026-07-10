/// Retrieves the value associated with a given key from a URL query string.
///
/// # Arguments
///
/// * `queryUri` - A string slice representing the URL query string (e.g., "key1=value1&key2=value2").
/// * `key` - The key whose value should be retrieved from the query string.
///
/// # Returns
///
/// An `Option<String>` containing the value associated with the specified key if found, or `None` if the key is not present.
///
/// # Example
///
/// ```
/// let query = "foo=bar&baz=qux";
/// assert_eq!(getUrlQueryValueByKey(query, "foo"), Some("bar".to_string()));
/// assert_eq!(getUrlQueryValueByKey(query, "baz"), Some("qux".to_string()));
/// assert_eq!(getUrlQueryValueByKey(query, "missing"), None);
/// ```
pub mod SecureHttp;

pub fn get_url_query_value_by_key(query: &str, key: &str) -> Option<String> {
    form_urlencoded
        ::parse(query.as_bytes())
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v.into_owned())
}
