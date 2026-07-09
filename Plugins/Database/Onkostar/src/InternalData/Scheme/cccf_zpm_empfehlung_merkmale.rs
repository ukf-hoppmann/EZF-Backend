diesel::table! {
    dk_cccf_zpm_empfehlung_merkmale(eintrag_id) {
        eintrag_id -> Nullable<Integer>,
        feldname -> Nullable<Varchar>,
        feldwert -> Nullable<Varchar>,
    }
}
