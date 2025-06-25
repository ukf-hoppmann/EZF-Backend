/// Represents a row from the `resultData` table, containing information about a result entry,
/// including identifiers, dates, and status flags.
///
/// Fields:
/// - `id`: Primary key identifier for the result data.
/// - `piz`: Optional patient identifier.
/// - `conferencedate`: Optional date of the conference.
/// - `consentdate`: Optional date of consent.
/// - `created`: Optional timestamp when the entry was created.
/// - `changed`: Optional timestamp when the entry was last changed.
/// - `consented`: Optional flag indicating if consent was given.
/// - `deleted`: Optional flag indicating if the entry is marked as deleted.
///
/// Implements `OdbcSupportedType` for extraction from ODBC rows.
use chrono::{NaiveDate, NaiveDateTime};
use odbc::safe::AutocommitMode;
use serde::Serialize;
use std::error::Error;
use welds::WeldsModel;
use Common::Database::Odbc::OdbcSupportedType;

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

#[derive(Default, Debug, WeldsModel, sqlx::FromRow)]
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

impl OdbcSupportedType for ResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16,
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..(cols + 1) {
            match i {
                1 => {
                    this.id = cursor.get_data::<i32>(i as u16)?.unwrap();
                }
                2 => {
                    this.piz = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                3 => {
                    let date_struct = cursor
                        .get_data::<odbc::ffi::SQL_DATE_STRUCT>(i as u16)?
                        .unwrap();
                    this.conferencedate = Some(
                        chrono::NaiveDate::from_ymd_opt(
                            date_struct.year as i32,
                            date_struct.month as u32,
                            date_struct.day as u32,
                        )
                        .unwrap(),
                    );
                }
                4 => {
                    let date_struct = cursor
                        .get_data::<odbc::ffi::SQL_DATE_STRUCT>(i as u16)?
                        .unwrap();
                    this.consentdate = Some(
                        chrono::NaiveDate::from_ymd_opt(
                            date_struct.year as i32,
                            date_struct.month as u32,
                            date_struct.day as u32,
                        )
                        .unwrap(),
                    );
                }
                5 => {
                    let ts = cursor
                        .get_data::<odbc::ffi::SQL_TIMESTAMP_STRUCT>(i as u16)?
                        .unwrap();
                    this.created = Some(
                        chrono::NaiveDate::from_ymd_opt(
                            ts.year as i32,
                            ts.month as u32,
                            ts.day as u32,
                        )
                        .unwrap()
                        .and_hms_micro_opt(
                            ts.hour as u32,
                            ts.minute as u32,
                            ts.second as u32,
                            ts.fraction as u32,
                        )
                        .unwrap(),
                    );
                }
                6 => {
                    let ts = cursor
                        .get_data::<odbc::ffi::SQL_TIMESTAMP_STRUCT>(i as u16)?
                        .unwrap();
                    this.changed = Some(
                        chrono::NaiveDate::from_ymd_opt(
                            ts.year as i32,
                            ts.month as u32,
                            ts.day as u32,
                        )
                        .unwrap()
                        .and_hms_micro_opt(
                            ts.hour as u32,
                            ts.minute as u32,
                            ts.second as u32,
                            ts.fraction as u32,
                        )
                        .unwrap(),
                    );
                }
                7 => {
                    this.consented = Some(cursor.get_data::<bool>(i as u16)?.unwrap());
                }
                8 => {
                    this.deleted = Some(cursor.get_data::<bool>(i as u16)?.unwrap());
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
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
