diesel::table! {
    data_catalogue_entry (id) {
        id -> Integer,
        property_catalogue_version_entry_id -> Nullable<Integer>,
        data_catalogue_id -> Integer,
        /* name -> Nullable<Varchar>,
        name_export -> Nullable<Varchar>,
        description -> Nullable<Text>,
        #[sql_name = "type"]
        type_ -> Nullable<Varchar>,
        scale_unit -> Nullable<Varchar>,
        max_length -> Nullable<Integer>,
        default_value -> Nullable<Varchar>,
        is_active -> Bool,
        is_filterable -> Bool,
        range_from -> Nullable<Double>,
        range_until -> Nullable<Double>,
        is_multiple_choice -> Bool,
        position -> Nullable<Double>,
        note -> Nullable<Text>,
        is_date_estimate_allowed -> Bool,
        is_date_unknown_allowed -> Bool,
        oe_choice_options -> Nullable<Integer>,
        fachabteilungsbezug -> Bool,
        feste_nachkommastellen -> Nullable<Integer>,
        sid -> Nullable<Integer>,
        guid -> Nullable<Binary>,
        revision -> Nullable<Integer>, */
    }
}
