/// Represents a simplified view of a patient row retrieved from the database.
///
/// This struct is used for serialization and deserialization of patient data,
/// mapping database columns to Rust fields. It is designed to be used with
/// SQL Server (MSSQL) rows and supports conversion from a database row using
/// the `SequentiallyData` trait.
///
/// # Fields
/// - `patient_id`: The unique identifier of the patient (maps to "Id").
/// - `created_by`: The user who created the patient record (maps to "createdBy").
/// - `primary_hospital_id`: The primary hospital associated with the patient (maps to "primary_hospital_id").
/// - `first_name`: The patient's first name (maps to "first_name").
/// - `last_name`: The patient's last name (maps to "last_name").
/// - `date_of_birth`: The patient's date of birth as a string in "YYYY-MM-DD" format (maps to "date_of_birth").
/// - `sex`: The patient's sex (maps to "sex").
///
/// # Implementation Notes
/// Implements the `SequentiallyData` trait for conversion from `MssqlRowWrapper`.
/// The `date_of_birth` field is formatted as a string, and empty if the value is `NULL` in the database.
use Common::Database::MsSql::SequentiallyData;
use chrono::NaiveDate;
use serde::{ Deserialize, Serialize };
use welds::connections::row::MssqlRowWrapper;

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct SimplePatientRow {
    #[serde(rename = "Id")]
    pub patient_id: String,
    #[serde(rename = "createdBy")]
    pub created_by: String,
    #[serde(rename = "primary_hospital_id")]
    pub primary_hospital_id: String,
    #[serde(rename = "first_name")]
    pub first_name: String,
    #[serde(rename = "last_name")]
    pub last_name: String,
    #[serde(rename = "date_of_birth")]
    pub date_of_birth: String,
    #[serde(rename = "sex")]
    pub sex: String,
}

impl SequentiallyData<MssqlRowWrapper> for SimplePatientRow {
    type Error = welds::connections::Error;

    fn try_from(row: &MssqlRowWrapper) -> Result<Self, Self::Error> {
        let mut this = SimplePatientRow::default();
        let mut iter = row.cells().into_iter();
        while let Some(cell) = iter.next() {
            let name = cell.column().name();
            match name {
                "Id" => {
                    this.patient_id = row.try_get(name)?;
                }
                "createdBy" => {
                    this.created_by = row.try_get(name)?;
                }
                "primary_hospital_id" => {
                    this.primary_hospital_id = row.try_get(name)?;
                }
                "first_name" => {
                    this.first_name = row.try_get(name)?;
                }
                "last_name" => {
                    this.last_name = row.try_get(name)?;
                }
                "date_of_birth" => {
                    let data = row.try_get::<Option<NaiveDate>>(name)?;
                    this.date_of_birth = match data {
                        Some(date) => date.format("%Y-%m-%d").to_string(),
                        None => String::default(),
                    };
                }
                "sex" => {
                    this.sex = row.try_get(name)?;
                }
                _ => {
                    // Ignore any other columns
                }
            }
        }
        Ok(this)
    }
}
