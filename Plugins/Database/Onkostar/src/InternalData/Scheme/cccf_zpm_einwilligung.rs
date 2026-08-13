diesel::table! {
    dk_cccf_zpm_einwilligung_v2 (id) {
        id -> Integer,
        /* befunduebermittlung -> Nullable<Bool>,
        bemerkung -> Nullable<Text>,
        datenschutz -> Nullable<Bool>,
        datum -> Nullable<Date>,
        #[max_length = 10]
        datum_acc -> Nullable<Varchar>,
        erweiterte_diagnostik -> Nullable<Bool>,
        freeze -> Nullable<Bool>,
        freeze_o -> Nullable<Bool>,
        gendiagnostikgesetz -> Nullable<Bool>,
        kontakt_db_abgleich -> Nullable<Bool>,
        kontakt_info_biomaterial -> Nullable<Bool>,
        liquid_biopsy -> Nullable<Bool>,
        teilnahme_reg_studie -> Nullable<Bool>,
        #[max_length = 64]
        version -> Nullable<Varchar>,
        version_propcat_version -> Nullable<Integer>, */
        bwhealthcloud -> Nullable<Bool>,
        //off_label_ev -> Nullable<Bool>,
    }
}
