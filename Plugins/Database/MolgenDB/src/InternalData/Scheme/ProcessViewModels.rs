/// Represents the value of a form field, including metadata and possible value types.
///
/// # Fields
/// - `formId`: Optional identifier of the form.
/// - `formPos`: Optional position of the form.
/// - `fieldId`: Optional identifier of the field.
/// - `fieldLabel`: Optional label of the field.
/// - `fieldName`: Optional name of the field.
/// - `fieldAbbreviation`: Optional abbreviation of the field.
/// - `fieldType`: Optional type of the field.
/// - `fieldMandatory`: Optional flag indicating if the field is mandatory.
/// - `fieldPos`: Optional position of the field.
/// - `fieldActive`: Optional flag indicating if the field is active.
/// - `parentFormValueId`: Optional parent form value ID, used for field options with child forms.
/// - `textvalue`: Optional string value.
/// - `numbervalue`: Optional numeric value.
/// - `boolvalue`: Optional boolean value.
/// - `datevalue`: Optional date value as a string.
/// - `enumvalue`: Optional enum value as a string.
use odbc::safe::AutocommitMode;
use serde::{ Deserialize, Serialize };
use serde_json::Value;
use chrono::NaiveDate;
use std::{ collections::HashMap, error::Error };
use welds::{ WeldsModel, connections::row::MssqlRowWrapper };
use Common::Database::{ MsSql::SequentiallyData, Odbc::OdbcSupportedType };

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct FieldValue {
    // ───────── Metadaten ─────────
    pub formId: Option<String>,
    pub formPos: Option<i32>,
    pub fieldId: Option<String>,
    pub fieldLabel: Option<String>,
    pub fieldName: Option<String>,
    pub fieldAbbreviation: Option<String>,
    pub fieldType: Option<String>,
    pub fieldMandatory: Option<bool>,
    pub fieldPos: Option<i32>,
    pub fieldActive: Option<bool>,

    // only for field options with child forms
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parentFormValueId: Option<String>,

    // ───────── Werte ─────────
    #[serde(skip_serializing_if = "Option::is_none")]
    pub textvalue: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub numbervalue: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boolvalue: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub datevalue: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enumvalue: Option<String>,
}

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

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "aggregatedPivotColumns")]
pub(crate) struct AggregatedPivotColumns {
    #[welds(primary_key)]
    pub pivotColumns: String,
}

impl OdbcSupportedType for AggregatedPivotColumns {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
            match i {
                1 => {
                    this.pivotColumns = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}
