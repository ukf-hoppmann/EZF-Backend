//! Module schema which is generated automatically by diesel

use chrono::{NaiveDate, NaiveDateTime};
use serde::Serialize;
use welds::WeldsModel;

pub mod anamnese;
pub mod begleiterkrankung;
pub mod cccf_zpm_einwilligung;
pub mod cccf_zpm_empfehlung;
pub mod cccf_zpm_empfehlung_merkmale;
pub mod cccf_zpm_kosten;
pub mod cccf_zpm_tumorkonferenz;
pub mod data_catalogue_entry;
pub mod data_form;
pub mod data_form_entry;
pub mod diagnose;
pub mod diagnostik;
pub mod einwilligung;
pub mod erkrankung;
pub mod erkrankung_prozedur;
pub mod krankenkasse;
pub mod logic;
pub mod molekulargenetik;
pub mod organisationunit;
pub mod pathologie;
pub mod patient;
pub mod property_catalogue;
pub mod property_catalogue_version;
pub mod property_catalogue_version_entry;
pub mod prozedur;
pub mod stadium;
pub mod studie;
pub mod studie_intern;
pub mod substanz;
pub mod systemtherapie;
pub mod verlauf;
pub mod weitereklassifikation;

#[derive(Debug, WeldsModel, sqlx::FromRow)]
#[welds(table = "resultData")]
pub(crate) struct ResultData {
    #[welds(primary_key)]
    pub id: i32,
    pub piz: Option<String>,
    pub conferencedate: Option<NaiveDate>,
    pub consentdate: Option<NaiveDate>,
    pub created: Option<NaiveDateTime>,
    pub changed: Option<NaiveDateTime>,
    pub consented: Option<bool>,
    pub deleted: Option<bool>,
}

/// Model that safes the last change in Onkostar
#[derive(Default, Clone, PartialEq, Eq, Debug, Serialize, WeldsModel, sqlx::FromRow)]
#[welds(table = "patient_log")]
pub struct MetaData {
    #[serde(skip_serializing)]
    pub piz: Option<String>,
    pub angelegt_am: Option<NaiveDateTime>,
    #[serde(skip_serializing)]
    pub geandert_am: Option<NaiveDateTime>,
}
