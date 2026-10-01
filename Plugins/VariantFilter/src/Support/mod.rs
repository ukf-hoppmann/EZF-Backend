//! VariantFilter-local technical helpers.
//!
//! SQL assets belong to the plugin and therefore stay inside the plugin rather
//! rather than depending on shared application-wide database helpers.

use rust_embed::RustEmbed;

pub(crate) fn read_sql_asset<T: RustEmbed>(path: &str) -> Option<String> {
    T::get(path).and_then(|resource| String::from_utf8(resource.data.into_owned()).ok())
}
