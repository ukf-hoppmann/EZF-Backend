//! This module provides filtering utilities for database queries, including constants and embedded SQL scripts
//! for different filter types. It exposes the `FilterQuery` submodule and the internal `SqlScripts` module,
//! which contains constants for filter value keys, table names, and SQL script filenames used in view filtering.
//!
//! The `SqlScripts` module embeds SQL templates from the `templates/viewfilter/` directory using `rust_embed`,
//! and provides a function `getViewFilterPartQuery` to retrieve the contents of these embedded SQL files by name.
//!
//! # Modules
//! - `FilterQuery`: Public submodule for filter query logic.
//! - `SqlScripts`: Internal module containing constants and functions for SQL script management.
//!
//! # Usage
//! Use the constants in `SqlScripts` to reference filter value keys and table names, and use
//! `getViewFilterPartQuery` to load embedded SQL scripts for constructing dynamic queries.
pub mod FilterQuery;

pub(crate) mod SqlScripts {
    use rust_embed::RustEmbed;

    #[derive(RustEmbed)]
    #[folder = "templates/viewfilter/"]
    struct ViewFilterAssets;

    pub(crate) const TEXT_VALUE: &'static str = "textValue";
    pub(crate) const BOOL_VALUE: &'static str = "boolValue";
    pub(crate) const NUMBER_VALUE: &'static str = "numberValue";
    pub(crate) const ENUM_VALUE: &'static str = "enumValue";
    pub(crate) const DATETIME_VALUE: &'static str = "dateValue";
    pub(crate) const FORMFORM_VALUE: &'static str = "formFormValue";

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
