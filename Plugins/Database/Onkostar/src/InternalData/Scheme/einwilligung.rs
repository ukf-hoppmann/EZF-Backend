//!Schema of table dk_einwilligung from onkostar

diesel::table! {
    dk_einwilligung (id) {
        id -> Integer,
        /* unterrichtung -> Nullable<Varchar>,
        unterrichtung_propcat_version -> Nullable<Integer>,*/
        datum -> Nullable<Date>,/*
        datum_acc -> Nullable<Varchar>, */
        einwilligungtudok -> Nullable<Varchar>,
        einwilligungtudok_propcat_version -> Nullable<Integer>,/* 
        einwilligungexternestelle -> Nullable<Varchar>,
        einwilligungexternestelle_propcat_version -> Nullable<Integer>,
        datumeinwilligungtudok -> Nullable<Date>,
        datumeinwilligungtudok_acc -> Nullable<Varchar>,
        datumeinwilligungextstelle -> Nullable<Date>,
        datumeinwilligungextstelle_acc -> Nullable<Varchar>,
        datumunterrichtung -> Nullable<Date>,
        datumunterrichtung_acc -> Nullable<Varchar>,
        widerspruchmeldung -> Nullable<Varchar>,
        widerspruchmeldung_propcat_version -> Nullable<Integer>,
        meldebegruendung -> Nullable<Varchar>,
        meldebegruendung_propcat_version -> Nullable<Integer>,
        bemerkung -> Nullable<Text>,
        einwilligungpcostudie -> Nullable<Varchar>,
        einwilligungpcostudie_propcat_version -> Nullable<Integer>,
        einwmeldungverlaeufe -> Nullable<Varchar>,
        einwmeldungverlaeufe_propcat_version -> Nullable<Integer>, */
    }
}
