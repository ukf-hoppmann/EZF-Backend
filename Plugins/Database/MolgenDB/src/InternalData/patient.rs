/// Represents a patient record in the database.
///
/// This struct maps to the `patients` table and contains fields for patient identification,
/// personal information, and metadata about record creation.
///
/// # Fields
/// - `id`: The unique identifier for the patient (primary key).
/// - `first_name`: The patient's first name (optional).
/// - `last_name`: The patient's last name (optional).
/// - `primary_hospital_id`: The identifier of the primary hospital associated with the patient (optional).
/// - `date_of_birth`: The patient's date of birth (optional).
/// - `sex`: The patient's sex (optional).
/// - `created_at`: The timestamp when the record was created.
/// - `created_by`: The identifier of the user who created the record.
///
/// # ODBC Integration
/// Implements `OdbcSupportedType` to allow extraction of patient data from an ODBC cursor.
/// The `extract_from_row` method maps each column from the database row to the corresponding struct field,
/// handling optional values and converting date/time types as needed.
use chrono::{NaiveDate, NaiveDateTime};
use odbc::safe::AutocommitMode;
use std::error::Error;
use welds::prelude::*;
use Common::Database::Odbc::OdbcSupportedType;

#[derive(Default, Debug, Clone, WeldsModel, sqlx::FromRow)]
#[welds(table = "patients")]
pub(crate) struct DBPatient {
    #[welds(primary_key)]
    pub id: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub primary_hospital_id: Option<String>,
    pub date_of_birth: Option<NaiveDate>,
    pub sex: Option<String>,
    pub created_at: NaiveDateTime,
    pub created_by: String,
}

impl OdbcSupportedType for DBPatient {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16,
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..(cols + 1) {
            match i {
                1 => {
                    this.id = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                2 => {
                    this.first_name = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                3 => {
                    this.last_name = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                4 => {
                    this.primary_hospital_id = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                5 => {
                    let date_struct = cursor
                        .get_data::<odbc::ffi::SQL_DATE_STRUCT>(i as u16)?
                        .unwrap();
                    this.date_of_birth = Some(
                        chrono::NaiveDate::from_ymd_opt(
                            date_struct.year as i32,
                            date_struct.month as u32,
                            date_struct.day as u32,
                        )
                        .unwrap(),
                    );
                }
                6 => {
                    this.sex = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                7 => {
                    let ts = cursor
                        .get_data::<odbc::ffi::SQL_TIMESTAMP_STRUCT>(i as u16)?
                        .unwrap();
                    this.created_at = chrono::NaiveDate::from_ymd_opt(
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
                    .unwrap();
                }
                8 => {
                    this.created_by = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}
