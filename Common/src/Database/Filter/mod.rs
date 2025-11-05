pub mod FilterQuery;

pub(crate) mod SqlScripts {
    use rust_embed::RustEmbed;

    #[derive(RustEmbed)]
    #[folder = "templates/viewfilter/"]
    struct ViewFilterAssets;

    pub(crate) const VALUEIDLIST_VALUE: &'static str = "fv.value";
    pub(crate) const VALUEIDLIST_DATE_VALUE: &'static str = "fv.[start]";
    pub(crate) const VALUEENUMERATION_VALUE: &'static str = "eo.enum_option";

    pub(crate) const FILTERED_PATIENT_ID_LIST_TEXT_TABLE: &'static str =
        "@filteredPatientIdListText{}";
    pub(crate) const FILTERED_PATIENT_ID_LIST_DATE_TABLE: &'static str =
        "@filteredPatientIdListDate{}";
    pub(crate) const FILTERED_PATIENT_ID_LIST_ENUM_TABLE: &'static str =
        "@filteredPatientIdListEnum{}";
    pub(crate) const FILTERED_PATIENT_ID_LIST_NUMBER_TABLE: &'static str =
        "@filteredPatientIdListNumber{}";
    pub(crate) const FILTERED_PATIENT_ID_LIST_BOOLEAN_TABLE: &'static str =
        "@filteredPatientIdListBoolean{}";
    pub(crate) const DECLARE_FILTERED_PATIENT_IDLIST: &'static str =
        "DECLARE {} TABLE (patId uniqueidentifier);";

    pub(crate) const QUERY_VIEWFILTERPART_MAIN: &'static str = "viewfilterpart_main.sql";
    pub(crate) const QUERY_VIEWFILTERPART_BOOLEANVALUES: &'static str =
        "viewfilterpart_booleanvalues.sql";
    pub(crate) const QUERY_VIEWFILTERPART_DATEVALUES: &'static str =
        "viewfilterpart_datevalues.sql";
    pub(crate) const QUERY_VIEWFILTERPART_NUMBERVALUES: &'static str =
        "viewfilterpart_numbervalues.sql";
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
