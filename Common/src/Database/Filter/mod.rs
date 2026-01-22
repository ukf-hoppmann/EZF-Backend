//! This module provides SQL script constants and utilities for handling view filter queries in the database layer.
//!
//! # Modules
//! - `FilterQuery`: Publicly exposed submodule for filter query logic.
//! - `SqlScripts`: Internal module containing embedded SQL scripts and related constants.
//!
//! # SqlScripts Module
//! The `SqlScripts` module embeds SQL script files from the `templates/viewfilter/` directory using the `rust_embed` crate.
//! It provides constants for various SQL table and column names used in filtering patient data, as well as the names of embedded SQL script files.
//!
//! ## Constants
//! - `VALUEIDLIST_VALUE`, `VALUEIDLIST_DATE_VALUE`, `VALUEENUMERATION_VALUE`: Column names for different value types.
//! - `FILTERED_PATIENT_ID_LIST_*_TABLE`: Table name templates for filtered patient ID lists by value type.
//! - `DECLARE_FILTERED_PATIENT_IDLIST`: Template for declaring a filtered patient ID list table.
//! - `QUERY_VIEWFILTERPART_*`: Filenames of embedded SQL scripts for different filter parts.
//!
//! ## Functions
//! - `getViewFilterPartQuery(part: &'static str) -> Option<String>`: Retrieves the content of an embedded SQL script by name, returning it as a `String` if found.
//!
//! # Usage
//! Use the constants to reference SQL table/column names and script files, and use `getViewFilterPartQuery` to load SQL script content at runtime.
pub mod FilterQuery;

pub(crate) mod SqlScripts {
    use rust_embed::RustEmbed;

    #[derive(RustEmbed)]
    #[folder = "templates/viewfilter/"]
    struct ViewFilterAssets;

    pub(crate) const TEXT_VALUE: &'static str = "textValue";
    pub(crate) const BOOL_VALUE: &'static str = "boolValue";
    pub(crate) const NUMBER_VALUE: &'static str = "numValue";
    pub(crate) const ENUM_VALUE: &'static str = "enumValue";
    pub(crate) const DATETIME_VALUE: &'static str = "datetimeValue";

    pub(crate) const VALUEIDLIST_VALUE: &'static str = "fv.value";
    pub(crate) const VALUEIDLIST_DATE_VALUE: &'static str = "fv.[start]";
    pub(crate) const VALUEENUMERATION_VALUE: &'static str = "eo.enum_option";

    pub(crate) const FILTERED_PATIENT_ID_LIST_TEXT_TABLE: &'static str =
        "@filteredPatientIdListText{}";
    pub(crate) const FILTERED_PATIENT_ID_LIST_DATE_TABLE: &'static str =
        "@filteredPatientIdListDate{}";
    pub(crate) const FILTERED_PATIENT_ID_LIST_ENUM_TABLE: &'static str =
        "@filteredPatientIdListEnum{}";
    pub(crate) const FILTERED_PATIENT_ID_LIST_INTEGER_TABLE: &'static str =
        "@filteredPatientIdListInteger{}";
    pub(crate) const FILTERED_PATIENT_ID_LIST_FLOAT_TABLE: &'static str =
        "@filteredPatientIdListFloat{}";
    pub(crate) const FILTERED_PATIENT_ID_LIST_BOOLEAN_TABLE: &'static str =
        "@filteredPatientIdListBoolean{}";
    pub(crate) const DECLARE_FILTERED_PATIENT_IDLIST: &'static str =
        "DECLARE {} TABLE (id uniqueidentifier, formvalueId uniqueidentifier);";

    pub(crate) const QUERY_VIEWFILTERPART_MAIN: &'static str = "viewfilterpart_main.sql";
    pub(crate) const QUERY_VIEWFILTERPART_BOOLEANVALUES: &'static str =
        "viewfilterpart_booleanvalues.sql";
    pub(crate) const QUERY_VIEWFILTERPART_DATEVALUES: &'static str =
        "viewfilterpart_datevalues.sql";
    pub(crate) const QUERY_VIEWFILTERPART_INTEGERVALUES: &'static str =
        "viewfilterpart_integervalues.sql";
    pub(crate) const QUERY_VIEWFILTERPART_FLOATVALUES: &'static str =
        "viewfilterpart_floatvalues.sql";
    pub(crate) const QUERY_VIEWFILTERPART_TEXTVALUES: &'static str =
        "viewfilterpart_textvalues.sql";
    pub(crate) const QUERY_VIEWFILTERPART_ENUMVALUES: &'static str =
        "viewfilterpart_enumvalues.sql";
    pub(crate) const QUERY_VIEWFILTERPART_SORTING: &'static str = "viewfilterpart_sorting.sql";

    pub(crate) fn getViewFilterPartQuery(part: &'static str) -> Option<String> {
        let ref resourceOption = ViewFilterAssets::get(part);
        if let Some(resource) = resourceOption.as_ref() {
            let expression = std::str::from_utf8(resource.data.as_ref())
                .unwrap()
                .to_string();
            return Some(expression);
        }

        None
    }
}
