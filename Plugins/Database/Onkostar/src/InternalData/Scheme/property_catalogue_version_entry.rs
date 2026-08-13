diesel::table! {
    property_catalogue_version_entry (id) {
        id -> Integer,
        property_version_id -> Integer,
        code -> Nullable<Varchar>,
        shortdesc -> Nullable<Varchar>,
        description -> Nullable<Text>,
        note -> Nullable<Text>,
      /*  position -> Double,
        parent_code -> Nullable<Varchar>,
        path -> Nullable<Varchar>,
        #[sql_name = "type"]
        type_ -> Nullable<Varchar>,
        inclusion -> Nullable<Varchar>,
        exclusion -> Nullable<Varchar>,
        sex_code -> Nullable<Varchar>,
        definition -> Nullable<Varchar>,
        synonyms -> Nullable<Text>,  */
    }
}
