diesel::table! {
    dk_studie (id) {
        id -> Integer,
        datumeinschluss -> Nullable<Date>,
        /* datumeinschluss_acc -> Nullable<Varchar>,
        studie -> Nullable<Varchar>,
        studie_propcat_version -> Nullable<Integer>,
        datumabschluss -> Nullable<Date>,
        datumabschluss_acc -> Nullable<Varchar>,
        bemerkung -> Nullable<Text>,
        durchfuehrendeoe -> Nullable<Integer>,
        durchfuehrendeoe_fachabteilung -> Nullable<Integer>,
        durchfuehrendeoe_station -> Nullable<Integer>,
        patientennummer -> Nullable<Varchar>,
        internextern -> Nullable<Varchar>,
        internextern_propcat_version -> Nullable<Integer>,  */
    }
}
