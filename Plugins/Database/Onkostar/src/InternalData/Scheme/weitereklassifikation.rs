diesel::table! {
    dk_weitereklassifikation (id) {
        id -> Integer,
        klassifikation -> Nullable<Varchar>,
        klassifikation_propcat_version -> Nullable<Integer>,
        wert -> Nullable<Varchar>,
        wert_propcat_version -> Nullable<Integer>,
    }
}
