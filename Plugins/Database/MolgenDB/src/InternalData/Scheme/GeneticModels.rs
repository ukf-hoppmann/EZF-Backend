/// Represents a row from the `snvLoadJson` database table.
///
/// This struct maps to the `snvLoadJson` table and is used to deserialize
/// genetic variant data loaded from JSON sources. The `payload` field contains
/// the primary key and holds the JSON data string.
///
/// # Fields
///
/// * `payload` - The primary key field containing the JSON payload data as a String
///
/// # Example
///
/// ```no_run
/// let row_data = SnvLoadJsonRowResultData {
///     payload: String::from(r#"{"variant": "data"}"#),
/// };
/// ```
use Common::Database::Odbc::OdbcSupportedType;
use odbc::safe::AutocommitMode;
use welds::WeldsModel;
use std::error::Error;

#[derive(Default, Debug, Clone, WeldsModel)]
#[welds(table = "snvLoadJson")]
pub(crate) struct SnvLoadJsonRowResultData {
    #[welds(primary_key)]
    pub payload: String,
}

impl OdbcSupportedType for SnvLoadJsonRowResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut row = Self::default();
        for column in 1..=cols {
            match column {
                1 => {
                    row.payload = cursor.get_data::<String>(column as u16)?.unwrap_or_default();
                }
                _ => unreachable!(),
            }
        }
        Ok(row)
    }
}
