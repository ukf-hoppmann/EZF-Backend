//!Schema of table dk_cccf_zpm_kosten from onkostar

diesel::table! {
    dk_cccf_zpm_kosten (id) {
        id -> Integer,
        antragsdatum -> Nullable<Date>,
      //  antragsdatum_acc -> Nullable<Varchar>,
        antwortdatum -> Nullable<Date>,
      //  antwortdatum_acc -> Nullable<Varchar>,
      //  bemerkung -> Nullable<Text>,
        tumorkonferenz -> Nullable<Integer>,
        grundderablehnung -> Nullable<Varchar>,
        grundderablehnung_propcat_version -> Nullable<Integer>,
        bewilligungsstatus -> Nullable<Varchar>,
        bewilligungsstatus_propcat_version -> Nullable<Integer>,
    }
}
