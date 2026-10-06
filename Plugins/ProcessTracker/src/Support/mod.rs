//! ProcessTracker-local technical helpers.
//!
//! These helpers deliberately stay inside the plugin. They are not application-wide
//! database infrastructure and therefore must not depend on application-level database helpers.

use rust_embed::RustEmbed;

pub(crate) const DATABASE_TIMESTAMP_FORMAT: &str = "%Y-%m-%d %H:%M:%S.%f";

pub(crate) fn read_sql_asset<T: RustEmbed>(path: &str) -> Option<String> {
    T::get(path).and_then(|resource| String::from_utf8(resource.data.into_owned()).ok())
}
