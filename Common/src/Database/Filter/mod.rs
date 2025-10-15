pub mod FilterQuery;

pub(crate) mod SqlScripts {
    use rust_embed::RustEmbed;

    #[derive(RustEmbed)]
    #[folder = "templates/viewfilter/"]
    struct ViewFilterAssets;

    pub(crate) const VALUEIDLIST_VALUE: &'static str = "fv.value";
    pub(crate) const VALUEIDLIST_DATE_VALUE: &'static str = "fv.[start]";
    pub(crate) const VALUEENUMERATION_VALUE: &'static str = "eo.enum_option";

    pub(crate) const TMP_TABLE_FOR_VALUEIDLIST_TEXT: &'static str = "formValueIdList_text";
    pub(crate) const TMP_TABLE_FOR_VALUEIDLIST_DATE: &'static str = "formValueIdList_date";
    pub(crate) const TMP_TABLE_FOR_VALUEIDLIST_BOOL: &'static str = "formValueIdList_bool";
    pub(crate) const TMP_TABLE_FOR_VALUEIDLIST_ENUM: &'static str = "formValueIdList_enum";
    pub(crate) const TMP_TABLE_FOR_VALUEIDLIST_NUMBER: &'static str = "formValueIdList_number";

    pub(crate) const QUERY_VIEWFILTERPART_EMBEDDED: &'static str = "viewfilterpart_embedded.sql";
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
