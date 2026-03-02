/// Represents a process record in the database.
///
/// This struct maps to the `processes` table and is used for ORM operations.
/// It includes fields for the process ID, name, active status, creator, and creation timestamp.
///
/// # Fields
/// - `id`: The unique identifier for the process (primary key).
/// - `process_name`: The name of the process (optional).
/// - `active`: Indicates if the process is active (optional).
/// - `created_by`: The user who created the process.
/// - `created_at`: The timestamp when the process was created.
///
/// Implements [`OdbcSupportedType`] for extraction from ODBC result rows.
use chrono::NaiveDateTime;
use odbc::safe::AutocommitMode;
use std::error::Error;
use welds::prelude::*;
use Common::Database::Odbc::OdbcSupportedType;

#[derive(Default, Debug, Clone, WeldsModel, sqlx::FromRow)]
#[welds(table = "processes")]
pub(crate) struct DBProcess {
    #[welds(primary_key)]
    pub id: String,
    pub process_name: String,
    pub active: bool,
    pub created_by: String,
    pub created_at: NaiveDateTime,
    pub changed_at: NaiveDateTime,
}

impl OdbcSupportedType for DBProcess {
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
                    this.process_name = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                3 => {
                    this.active = cursor.get_data::<bool>(i as u16)?.unwrap();
                }
                4 => {
                    this.created_by = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                5 => {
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
                6 => {
                    let ts = cursor
                        .get_data::<odbc::ffi::SQL_TIMESTAMP_STRUCT>(i as u16)?
                        .unwrap();
                    this.changed_at = chrono::NaiveDate::from_ymd_opt(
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
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}
