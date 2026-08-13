//!Schema of table dk_cccf_zpm_tumorkonferenz from onkostar

diesel::table! {
    dk_cccf_zpm_tumorkonferenz (id) {
        id -> Integer,
        datum -> Nullable<Date>,
      //  datum_acc -> Nullable<Varchar>,
        llg_th_durchgefuert -> Nullable<Varchar>,
        llg_th_durchgefuert_propcat_version -> Nullable<Integer>,
       /*  progress_llg_therapie -> Nullable<Varchar>,
        progress_llg_therapie_propcat_version -> Nullable<Integer>,
        fragestellung -> Nullable<Text>,
        teilnehmer -> Nullable<Text>, */
    }
}
