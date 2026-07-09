//!Schema of table dk_molekulargenetik from onkostar

diesel::table! {
    dk_molekulargenetik (id) {
        id -> Integer,
        bemerkung -> Nullable<Text>,
        datum -> Nullable<Date>,
      //  datum_acc -> Nullable<Varchar>,
        durchfuehrendeoe -> Nullable<Integer>,
        durchfuehrendeoe_fachabteilung -> Nullable<Integer>,
        durchfuehrendeoe_station -> Nullable<Integer>,
        einsendenummer -> Nullable<Varchar>,
       /* internextern -> Nullable<Varchar>,
        internextern_propcat_version -> Nullable<Integer>,*/
        probenmaterial -> Nullable<Varchar>,
        probenmaterial_propcat_version -> Nullable<Integer>,
        moldiagmethodeandere -> Nullable<Varchar>,/*
        analyseid -> Nullable<Integer>,
        dokumentation -> Nullable<Varchar>,
        dokumentation_propcat_version -> Nullable<Integer>,
        artinsituhybridisierung -> Nullable<Varchar>,
        artinsituhybridisierung_propcat_version -> Nullable<Integer>, */
        entnahmedatum -> Nullable<Date>,
       /*  entnahmedatum_acc -> Nullable<Varchar>,
        referenzgenom -> Nullable<Varchar>,
        referenzgenom_propcat_version -> Nullable<Integer>,*/
        analysemethoden_propcat_version -> Nullable<Integer>, 
        tumorzellgehalt -> Nullable<Double>,
        analysemethode -> Nullable<Varchar>,
        //analysemethode_propcat_version -> Nullable<Integer>,
        materialfixierung -> Nullable<Varchar>,
        materialfixierung_propcat_version -> Nullable<Integer>,
       /* artdersequenzierung -> Nullable<Varchar>,
        artdersequenzierung_propcat_version -> Nullable<Integer>,
        probeid -> Nullable<Integer>,
        nukleinsaeure -> Nullable<Varchar>,
        nukleinsaeure_propcat_version -> Nullable<Integer>,
        panel -> Nullable<Varchar>,
        panel_propcat_version -> Nullable<Integer>, */
        befund -> Nullable<Text>,
       /*  seqkittyp -> Nullable<Varchar>,
        seqkittyp_propcat_version -> Nullable<Integer>,
        tumormutationalburden -> Nullable<Double>,
        sequenziergeraet -> Nullable<Varchar>,
        sequenziergeraet_propcat_version -> Nullable<Integer>,
        seqkithersteller -> Nullable<Varchar>,
        seqkithersteller_propcat_version -> Nullable<Integer>,
        ergebnismsi -> Nullable<Varchar>,
        ergebnismsi_propcat_version -> Nullable<Integer>,
        seqpipeline -> Nullable<Varchar>,
        seqpipeline_propcat_version -> Nullable<Integer>, */
        icdo3lokalisation -> Nullable<Varchar>,
       // icdo3lokalisation_propcat_version -> Nullable<Integer>,
        entnahmemethode -> Nullable<Varchar>,
        entnahmemethode_propcat_version -> Nullable<Integer>,
       /* hrd -> Nullable<Varchar>,
        hrd_propcat_version -> Nullable<Integer>, */
    }
}
