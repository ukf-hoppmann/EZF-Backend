diesel::table! {
    dk_diagnostik (id) {
        id -> Integer,
        leistungszustand -> Nullable<Varchar>,
        leistungszustand_propcat_version -> Nullable<Integer>,
        /* abstandmesorektalefaszie -> Nullable<Double>,
        breslowdicke -> Nullable<Double>, */
        untersuchungsdatum -> Nullable<Date>,
       /*  untersuchungsdatum_acc -> Nullable<Varchar>,
        palpabel -> Nullable<Varchar>,
        palpabel_propcat_version -> Nullable<Integer>,
        birads -> Nullable<Varchar>,
        birads_propcat_version -> Nullable<Integer>,
        acr -> Nullable<Varchar>,
        acr_propcat_version -> Nullable<Integer>,
        befund -> Nullable<Text>,
        bemerkung -> Nullable<Text>, */
    }
}
