//!Schema of table dk_systemtherapie from onkostar

diesel::table! {
    dk_systemtherapie (id) {
        id -> Integer,
       /*  zyklengeplant -> Nullable<Integer>,
        zyklendurchgefuehrt -> Nullable<Integer>,
        grundunterbrechnung -> Nullable<Varchar>, */
        beendigung_sonstige_gruende -> Nullable<Varchar>,
       /* therapieart -> Nullable<Varchar>,
        therapieart_propcat_version -> Nullable<Integer>,
        intention -> Nullable<Varchar>,
        intention_propcat_version -> Nullable<Integer>,*/
        beendigungsstatus -> Nullable<Varchar>,
        beendigungsstatus_propcat_version -> Nullable<Integer>,
       /* durchfuehrendeoe -> Nullable<Integer>,
        durchfuehrendeoe_fachabteilung -> Nullable<Integer>,
        durchfuehrendeoe_station -> Nullable<Integer>,
        durchfuehrendeoe_propcat_version -> Nullable<Integer>,
        internextern -> Nullable<Varchar>,
        internextern_propcat_version -> Nullable<Integer>, */
        status -> Nullable<Varchar>,
        status_propcat_version -> Nullable<Integer>,
        grund -> Nullable<Varchar>,
        grund_propcat_version -> Nullable<Integer>,
        /*  protokoll -> Nullable<Integer>,
        protokoll_protokoll -> Nullable<Integer>,  */
        grundabbruch -> Nullable<Varchar>,
        grundabbruch_propcat_version -> Nullable<Integer>,
        /*grundunterbrechung -> Nullable<Varchar>,
        grundunterbrechung_propcat_version -> Nullable<Integer>,
        relation -> Nullable<Varchar>,
        relation_propcat_version -> Nullable<Integer>,
        ergebnis -> Nullable<Varchar>,
        ergebnis_propcat_version -> Nullable<Integer>,
        trastuzumab -> Nullable<Varchar>,
        trastuzumab_propcat_version -> Nullable<Integer>, */
        ende -> Nullable<Date>,
       /*  ende_acc -> Nullable<Varchar>,
        unterbrechungvon -> Nullable<Date>,
        unterbrechungvon_acc -> Nullable<Varchar>,
        unterbrechungbis -> Nullable<Date>,
        unterbrechungbis_acc -> Nullable<Varchar>, */
        datum -> Nullable<Date>,
       // datum_acc -> Nullable<Varchar>,
        beginn -> Nullable<Date>,
       /*  beginn_acc -> Nullable<Varchar>,
        cisplatin -> Nullable<Varchar>,
        cisplatin_propcat_version -> Nullable<Integer>,
        allesubstanzen -> Nullable<Bool>,
        nebenwirkungen -> Nullable<Varchar>,
        nebenwirkungen_propcat_version -> Nullable<Integer>,
        dosisreduktion -> Nullable<Varchar>,
        dosisreduktion_propcat_version -> Nullable<Integer>, */
        substanzen -> Nullable<Text>,
        bemerkung -> Nullable<Text>,
       /*  therapiearten_propcat_version -> Nullable<Integer>,
        adttherapieart2 -> Nullable<Varchar>,
        anmerkunglkr -> Nullable<Text>, */
        ecogvortherapie -> Nullable<Varchar>, 
        ecogvortherapie_propcat_version -> Nullable<Integer>,/*
        therapieunterbrechungbis -> Nullable<Date>,
        therapieunterbrechungbis_acc -> Nullable<Varchar>,
        therapieunterbrechung -> Nullable<Varchar>,
        therapieunterbrechung_propcat_version -> Nullable<Integer>,
        letztertherapietag -> Nullable<Date>,
        letztertherapietag_acc -> Nullable<Varchar>,
        therapieunterbrechungvon -> Nullable<Date>,
        therapieunterbrechungvon_acc -> Nullable<Varchar>, */
    }
}
