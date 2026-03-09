/// Represents the value of a field, including metadata and various possible value types.
///
/// # Fields
/// - `formId`: Optional identifier for the form.
/// - `fieldId`: Optional identifier for the field.
/// - `fieldLabel`: Optional label for the field.
/// - `fieldName`: Optional name for the field.
/// - `fieldAbbreviation`: Optional abbreviation for the field.
/// - `fieldType`: Optional type of the field.
/// - `fieldMandatory`: Optional flag indicating if the field is mandatory.
/// - `fieldPos`: Optional position of the field.
/// - `fieldActive`: Optional flag indicating if the field is active.
/// - `textvalue`: Optional text value.
/// - `numbervalue`: Optional numeric value.
/// - `boolvalue`: Optional boolean value.
/// - `datevalue`: Optional date value as a string.
/// - `enumvalue`: Optional enum value as a string.
/// - `extra`: Additional dynamic fields, flattened from the JSON object.
use odbc::safe::AutocommitMode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::error::Error;
use welds::WeldsModel;
use Common::Database::Odbc::OdbcSupportedType;

pub(crate) fn stripslashes(s: &str) -> Option<String> {
    let mut n = String::new();

    let mut chars = s.chars();

    while let Some(c) = chars.next() {
        n.push(match c {
            '\\' => chars.next()?,
            c => c,
        });
    }

    Some(n)
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct FieldValue {
    // ───────── Metadaten ─────────
    pub formId: String,
    pub formPos: Option<i32>,
    pub fieldId: String,
    pub fieldLabel: Option<String>,
    pub fieldName: Option<String>,
    pub fieldAbbreviation: Option<String>,
    pub fieldType: Option<String>,
    pub fieldMandatory: Option<bool>,
    pub fieldPos: Option<i32>,
    pub fieldActive: Option<bool>,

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
    // ───────── for FORM field result ─────────
    #[serde(skip_serializing_if = "Option::is_none")]
    pub formFormValue: Option<String>,
    // ───────── STATIC / Zukunft ─────────
    // #[serde(flatten)]
    // pub extra: HashMap<String, Value>,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct PatientRow {
    // ─────────────────────────
    // Statische Metadaten
    // ─────────────────────────
    #[serde(rename = "processId")]
    pub process_id: String,
    #[serde(rename = "createdBy")]
    pub created_by: String,
    #[serde(rename = "processValueId")]
    pub process_value_id: String,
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

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "aggregatedPivotColumns")]
pub(crate) struct AggregatedPivotColumns {
    #[welds(primary_key)]
    pub pivotColumns: String,
}

impl OdbcSupportedType for AggregatedPivotColumns {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16,
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..(cols + 1) {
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

#[derive(Default, Debug, Clone, WeldsModel)]
#[welds(table = "aggregatedPatientCount")]
pub(crate) struct AggregatedPatientCountResultData {
    #[welds(primary_key)]
    pub totalCount: i32,
}

impl OdbcSupportedType for AggregatedPatientCountResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16,
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..(cols + 1) {
            match i {
                1 => {
                    this.totalCount = cursor.get_data::<i32>(i as u16)?.unwrap();
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, Clone, WeldsModel)]
#[welds(table = "aggregatedPatients")]
pub(crate) struct AggregatedPatientsResultData {
    #[welds(primary_key)]
    pub resultJson: String,
}

impl OdbcSupportedType for AggregatedPatientsResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16,
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..(cols + 1) {
            match i {
                1 => {
                    this.resultJson = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}
