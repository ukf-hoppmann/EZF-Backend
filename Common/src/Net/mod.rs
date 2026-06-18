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

pub fn getUrlQueryValueByKey(queryUri: &str, key: &str) -> Option<String> {
    queryUri
        .trim()
        .split('&')
        .find(|s| s.starts_with(&format!("{}=", key.to_lowercase())))
        .and_then(|s| s.split('=').nth(1))
        .map(|s| s.to_string())
}

pub fn getUrlQueryValueByKeySeperatly(queryUri: &str, key: &str) -> Option<String> {
    queryUri
        .trim()
        .split('&')
        .find(|s| {
            let part = s.split('=').nth(0);
            part.is_some() && part.unwrap().to_lowercase().eq(&key.to_lowercase())
        })
        .and_then(|s| s.split('=').nth(1))
        .map(|s| s.to_string())
}
