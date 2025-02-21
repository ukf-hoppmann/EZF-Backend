pub(crate) mod Access;
pub(crate) mod Clinical;
pub(crate) mod Scheme;

pub mod DataSchemes {
    use rust_embed::RustEmbed;

    #[derive(RustEmbed)]
    #[folder = "schemes/"]
    pub(crate) struct ClinicalDataAsset;

    pub(crate) const CLINICALDATA: &'static str = "dbclinicalcore.json";
}

pub(crate) mod SqlScripts {
    use chrono::NaiveDate;
    use chrono::NaiveDateTime;
    use diesel::prelude::*;
    use rust_embed::RustEmbed;
    use serde::{Deserialize, Serialize};

    #[derive(RustEmbed)]
    #[folder = "sqlscripts/"]
    pub(crate) struct Assets;

    pub(crate) const LIMIT: &'static str = "Limit.sql";
    pub(crate) const PIZ_LIST: &'static str = "Pizlist.sql";
    pub(crate) const WHERECLAUSE_PATIENT_ID: &'static str = "WhereClausePatientID.sql";
    pub(crate) const WHERECLAUSE_GE_CHANGED: &'static str = "WhereClauseGEChanged.sql";
    pub(crate) const WHERECLAUSE_GT_CHANGED: &'static str = "WhereClauseGTChanged.sql";
    pub(crate) const WHERECLAUSE_GT_CREATED: &'static str = "WhereClauseGTCreated.sql";
    pub(crate) const WHERECLAUSE_LE_CREATED_OR_CHANGED: &'static str =
        "WhereClauseLECreatedORChanged.sql";
    pub(crate) const WHERECLAUSE_BETWEEN_CREATED_OR_CHANGED: &'static str =
        "WhereClauseBetweenCreateORChanged.sql";

    diesel::table! {
        resultData(id) {
            id -> Integer,
            piz -> Nullable<Varchar>,
            conferencedate -> Nullable<Date>,
            consentdate -> Nullable<Date>,
            created -> Nullable<Datetime>,
            changed -> Nullable<Datetime>,
            consented -> Nullable<Bool>,
            deleted -> Nullable<Bool>,
        }
    }

    #[derive(Serialize, Deserialize, Queryable, QueryableByName, Debug, Clone)]
    #[diesel(table_name = resultData)]
    pub(crate) struct ResultData {
        pub piz: Option<String>,
        pub conferencedate: Option<NaiveDate>,
        pub consentdate: Option<NaiveDate>,
        pub created: Option<NaiveDateTime>,
        pub changed: Option<NaiveDateTime>,
        pub consented: Option<bool>,
        pub deleted: Option<bool>,
    }
}
