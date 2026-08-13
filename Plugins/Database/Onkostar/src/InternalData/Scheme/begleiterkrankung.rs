diesel::table! {
    dk_begleiterkrankung (id) {
        id -> Integer,
        // datum -> Nullable<Date>,
        // datum_acc -> Nullable<Varchar>,
        diagnose -> Nullable<Varchar>,
        diagnose_propcat_version -> Nullable<Integer>,
        // diagnosetext -> Nullable<Varchar>,
        // bemerkung -> Nullable<Text>,
    }
}
