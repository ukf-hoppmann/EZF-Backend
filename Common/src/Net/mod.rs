/// Retrieves the value of a specified query parameter from a URL string.
///
/// # Arguments
///
/// * `url` - A string slice that holds the URL to search.
/// * `key` - The key of the query parameter to retrieve.
///
/// # Returns
///
/// An `Option<String>` containing the value associated with the specified key if found, or `None` if the key is not present.
///
/// # Example
///
/// ```
/// let url = "https://example.com/?foo=bar&baz=qux";
/// assert_eq!(getUrlQueryByKey(url, "foo"), Some("bar".to_string()));
/// assert_eq!(getUrlQueryByKey(url, "baz"), Some("qux".to_string()));
/// assert_eq!(getUrlQueryByKey(url, "missing"), None);
/// ```
pub mod SecureHttp;

custom_derive! {
    #[derive(Debug, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum UriQueryKey {
        PId = 0x1,
        FId = 0x2,
        Template = 0x3
    }
}

pub fn getUrlQueryValueByKey(queryUri: &'static str, key: &str) -> Option<String> {
    queryUri
        .trim()
        .to_lowercase()
        .split('&')
        .find(|s| s.starts_with(&format!("{}=", key.to_lowercase())))
        .and_then(|s| s.split('=').nth(1))
        .map(|s| s.to_string())
}
