/// Represents a user record in the `users` table.
///
/// This struct is used for database operations and implements the `OdbcSupportedType` trait
/// for extracting user data from ODBC query results. It also derives several traits for
/// ORM and row mapping.
///
/// # Fields
/// - `id`: The unique identifier for the user (primary key).
/// - `username`: The user's username (optional).
/// - `first_name`: The user's first name (optional).
/// - `last_name`: The user's last name (optional).
/// - `created_by`: The identifier of the user who created this record.
/// - `created_at`: The timestamp when the user was created.
///
/// # ODBC Extraction
/// Implements `OdbcSupportedType` to allow extraction from ODBC cursor rows, mapping each
/// column to the corresponding struct field. Handles conversion of SQL timestamp to `NaiveDateTime`.
use chrono::NaiveDateTime;
use odbc::safe::AutocommitMode;
use std::error::Error;
use welds::prelude::*;
use Common::Database::Odbc::OdbcSupportedType;

#[derive(Default, Debug, Clone, WeldsModel, sqlx::FromRow)]
#[welds(table = "users")]
pub(crate) struct DBUser {
    #[welds(primary_key)]
    pub id: String,
    pub username: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub api_key: Option<String>,
    pub created_by: String,
    pub created_at: NaiveDateTime,
    pub changed_at: NaiveDateTime,
}

impl OdbcSupportedType for DBUser {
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
                    this.username = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                3 => {
                    this.first_name = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                4 => {
                    this.last_name = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                5 => {
                    this.api_key = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                6 => {
                    this.created_by = cursor.get_data::<String>(i as u16)?.unwrap();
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
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}
