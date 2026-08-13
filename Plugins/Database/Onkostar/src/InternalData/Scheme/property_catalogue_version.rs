diesel::table! {
    property_catalogue_version (id) {
        id -> Integer,
        //version_number -> Integer,
        datacatalog_id -> Integer,
        /* valid_from -> Date,
        oid -> Varchar,
        description -> Nullable<Varchar>,
        aktiv -> Bit,
        sid -> Nullable<Integer>,
        guid -> Nullable<Binary>,
        revision -> Nullable<Integer>, */
    }
}
