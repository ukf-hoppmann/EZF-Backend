/// Represents a process record in the `processes` database table.
///
/// # Fields
/// - `id`: The unique identifier for the process (primary key).
/// - `process_name`: The name of the process, if available.
/// - `active`: Indicates whether the process is active.
/// - `created_by`: The user who created the process.
/// - `created_at`: The timestamp when the process was created.
///
/// # ODBC Integration
/// Implements the `OdbcSupportedType` trait to allow extraction of a `DBProcess`
/// instance from an ODBC cursor row. The extraction maps each column to the corresponding
/// struct field, including conversion from SQL timestamp to `NaiveDateTime`.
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
    pub process_name: Option<String>,
    pub active: Option<bool>,
    pub created_by: String,
    pub created_at: NaiveDateTime,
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
                    this.process_name = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                3 => {
                    this.active = Some(cursor.get_data::<bool>(i as u16)?.unwrap());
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
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}
