use serde::{ Deserialize, Serialize };
use serde_json::Value;
use chrono::NaiveDate;
use std::collections::HashMap;
use welds::connections::row::MssqlRowWrapper;
use Common::Database::MsSql::SequentiallyData;

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct ComplexPatientRow {
    // ─────────────────────────
    // Statische Metadaten
    // ─────────────────────────
    #[serde(rename = "Id")]
    pub process_value_id: String,
    #[serde(rename = "processId")]
    pub process_id: String,
    #[serde(rename = "createdBy")]
    pub created_by: String,
    #[serde(rename = "patientId")]
    pub patient_id: String,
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
    // ─────────────────────────
    // Dynamische PIVOT-Spalten
    // ─────────────────────────
    #[serde(flatten)]
    pub fields: HashMap<String, Value>,
}

impl SequentiallyData<MssqlRowWrapper> for ComplexPatientRow {
    type Error = welds::connections::Error;

    fn try_from(row: &MssqlRowWrapper) -> Result<Self, Self::Error> {
        let mut this = ComplexPatientRow::default();
        let mut iter = row.cells().into_iter();
        while let Some(cell) = iter.next() {
            let name = cell.column().name();
            match name {
                "Id" => {
                    this.process_value_id = row.try_get(name)?;
                }
                "processId" => {
                    this.process_id = row.try_get(name)?;
                }
                "createdBy" => {
                    this.created_by = row.try_get(name)?;
                }
                "patientId" => {
                    this.patient_id = row.try_get(name)?;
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
                    let val: String = row.try_get(name)?;
                    this.fields.insert(name.to_string(), Value::from(val.as_str()));
                }
            }
        }
        Ok(this)
    }
}
