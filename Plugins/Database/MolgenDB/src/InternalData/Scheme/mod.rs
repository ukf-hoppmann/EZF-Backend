//! This module defines a set of data structures representing various result data types
//! used internally in the MolgenDB plugin. Each struct corresponds to a specific table
//! or result set in the database and is annotated for use with the `welds` ORM.
//!
//! The structs implement the `OdbcSupportedType` trait, allowing them to be constructed
//! from ODBC cursor rows. The extraction logic maps each column in the result set to
//! the appropriate struct field, handling types such as `String`, `i32`, `f64`, `bool`,
//! and `chrono::NaiveDateTime`.
//!
//! # Structs
//! - `PatientResultData`: Represents patient result data with an ID and hospital ID.
//! - `PatientIdentifierResultData`: Contains a patient identifier.
//! - `PatientIdentifierListResultData`: Contains a list of patient identifiers with type and value.
//! - `FormListResultData`: Represents a list of forms with ID, name, and position.
//! - `FieldListResultData`: Represents a list of fields with name, type, mandatory flag, and order.
//! - `EnumOptionsResultData`: Represents enumeration options with position.
//! - `ProcessIdByProcessNameResultData`: Maps process names to process IDs.
//! - `FormIdByFormNameResultData`: Maps form names to form IDs.
//! - `FieldIdByFieldNameResultData`: Maps field names to field IDs.
//! - `ProcessValueIdResultData`: Contains process value information including timestamps and step.
//! - `ProcessValueIdByPatientIdResultData`: Process value data filtered by patient ID.
//! - `ProcessValueIdByPatientIdAndProcessIdResultData`: Process value data filtered by patient and process ID.
//! - `FormValueIdResultData`: Contains form value IDs.
//! - `EnumValueResultData`: Contains enumeration value data.
//! - `EnumOptionResultData`: Contains enumeration option data.
//! - `TextValueResultData`: Contains text value data.
//! - `NumberValueResultData`: Contains numeric value data.
//! - `DatetimeValueResultData`: Contains datetime value data.
//! - `BooleanValueResultData`: Contains boolean value data.
//!
//! # Implementation Details
//! - Each struct derives `Default`, `Debug`, and `WeldsModel` for ORM and debugging support.
//! - The `extract_from_row` method is implemented for each struct to map ODBC cursor data
//!   into the struct fields, handling optional and required values as appropriate.
//! - Timestamp fields are converted from `odbc::ffi::SQL_TIMESTAMP_STRUCT` to `chrono::NaiveDateTime`.
//!
//! # Usage
//! These structs are intended for use with database queries via ODBC, enabling type-safe
//! mapping of query results to Rust data structures for further processing within the application.
use chrono::NaiveDateTime;
use odbc::safe::AutocommitMode;
use std::error::Error;
use welds::WeldsModel;
use Common::Database::Odbc::OdbcSupportedType;

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "tableRowCountResultData")]
pub(crate) struct TableRowCountResultData {
    pub counter: i32,
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "patientResultData")]
pub(crate) struct PatientResultData {
    #[welds(primary_key)]
    pub id: String,
    pub hospital_id: String,
}

impl OdbcSupportedType for PatientResultData {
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
                    this.hospital_id = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "patientIdentifierListResultData")]
pub(crate) struct PatientIdentifierListResultData {
    #[welds(primary_key)]
    pub id: String,
    pub identifier_type: Option<String>,
    pub identifier_value: Option<String>,
}

impl OdbcSupportedType for PatientIdentifierListResultData {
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
                    this.identifier_type = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                3 => {
                    this.identifier_value = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "formListResultData")]
pub(crate) struct FormListResultData {
    #[welds(primary_key)]
    pub id: String,
    pub form_id: String,
    pub form_name: String,
    pub form_label: String,
    pub form_position: i32,
    pub active: bool,
}

impl OdbcSupportedType for FormListResultData {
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
                    this.form_id = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                3 => {
                    this.form_name = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                4 => {
                    this.form_label = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                5 => {
                    this.form_position = cursor.get_data::<i32>(i as u16)?.unwrap();
                }
                6 => {
                    this.active = cursor.get_data::<bool>(i as u16)?.unwrap();
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "fieldListResultData")]
pub(crate) struct FieldListResultData {
    #[welds(primary_key)]
    pub id: String,
    pub field_name: String,
    pub field_label: String,
    pub field_type: String,
    pub field_manatory: bool,
    pub field_order: i32,
    pub active: bool,
}

impl OdbcSupportedType for FieldListResultData {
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
                    this.field_name = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                3 => {
                    this.field_label = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                4 => {
                    this.field_type = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                5 => {
                    this.field_manatory = cursor.get_data::<bool>(i as u16)?.unwrap();
                }
                6 => {
                    this.field_order = cursor.get_data::<i32>(i as u16)?.unwrap();
                }
                7 => {
                    this.active = cursor.get_data::<bool>(i as u16)?.unwrap();
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "enumOptionsResultData")]
pub(crate) struct EnumOptionsResultData {
    #[welds(primary_key)]
    pub id: String,
    pub enum_option: String,
    pub position: i32,
}

impl OdbcSupportedType for EnumOptionsResultData {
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
                    this.enum_option = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                3 => {
                    this.position = cursor.get_data::<i32>(i as u16)?.unwrap();
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "processIdByProcessNameResultData")]
pub(crate) struct ProcessIdByProcessNameResultData {
    #[welds(primary_key)]
    pub id: String,
}

impl OdbcSupportedType for ProcessIdByProcessNameResultData {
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
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "formIdByFormNameResultData")]
pub(crate) struct FormIdByFormNameResultData {
    #[welds(primary_key)]
    pub id: String,
}

impl OdbcSupportedType for FormIdByFormNameResultData {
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
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "fieldIdByFieldNameResultData")]
pub(crate) struct FieldIdByFieldNameResultData {
    #[welds(primary_key)]
    pub id: String,
}

impl OdbcSupportedType for FieldIdByFieldNameResultData {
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
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "processValueIdResultData")]
pub(crate) struct ProcessValueIdResultData {
    #[welds(primary_key)]
    pub id: String,
    pub patientId: String,
    pub processId: String,
    pub currentStep: i32,
    pub active: bool,
    pub createdAt: NaiveDateTime,
}

impl OdbcSupportedType for ProcessValueIdResultData {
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
                    this.patientId = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                3 => {
                    this.processId = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                4 => {
                    this.currentStep = cursor.get_data::<i32>(i as u16)?.unwrap();
                }
                5 => {
                    this.active = cursor.get_data::<bool>(i as u16)?.unwrap();
                }
                6 => {
                    let ts = cursor
                        .get_data::<odbc::ffi::SQL_TIMESTAMP_STRUCT>(i as u16)?
                        .unwrap();
                    this.createdAt = chrono::NaiveDate::from_ymd_opt(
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

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "processValueIdByPatientIdResultData")]
pub(crate) struct ProcessValueIdByPatientIdResultData {
    #[welds(primary_key)]
    pub id: String,
    pub patientId: String,
    pub processId: String,
    pub currentStep: i32,
    pub active: bool,
    pub createdAt: NaiveDateTime,
}

impl OdbcSupportedType for ProcessValueIdByPatientIdResultData {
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
                    this.patientId = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                3 => {
                    this.processId = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                4 => {
                    this.currentStep = cursor.get_data::<i32>(i as u16)?.unwrap();
                }
                5 => {
                    this.active = cursor.get_data::<bool>(i as u16)?.unwrap();
                }
                6 => {
                    let ts = cursor
                        .get_data::<odbc::ffi::SQL_TIMESTAMP_STRUCT>(i as u16)?
                        .unwrap();
                    this.createdAt = chrono::NaiveDate::from_ymd_opt(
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

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "processValueIdByPatientAndProcessIdResultData")]
pub(crate) struct ProcessValueIdByPatientIdAndProcessIdResultData {
    #[welds(primary_key)]
    pub id: String,
    pub patientId: String,
    pub processId: String,
    pub currentStep: i32,
    pub active: bool,
    pub createdAt: NaiveDateTime,
}

impl OdbcSupportedType for ProcessValueIdByPatientIdAndProcessIdResultData {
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
                    this.patientId = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                3 => {
                    this.processId = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                4 => {
                    this.currentStep = cursor.get_data::<i32>(i as u16)?.unwrap();
                }
                5 => {
                    this.active = cursor.get_data::<bool>(i as u16)?.unwrap();
                }
                6 => {
                    let ts = cursor
                        .get_data::<odbc::ffi::SQL_TIMESTAMP_STRUCT>(i as u16)?
                        .unwrap();
                    this.createdAt = chrono::NaiveDate::from_ymd_opt(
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

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "processValueIdsByProcessIdResultData")]
pub(crate) struct ProcessValueIdsByProcessIdResultData {
    #[welds(primary_key)]
    pub id: String,
    pub patient_id: String,
    pub process_id: String,
    pub created_by: String,
}

impl OdbcSupportedType for ProcessValueIdsByProcessIdResultData {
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
                    this.patient_id = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                3 => {
                    this.process_id = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                4 => {
                    this.created_by = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "formValueIdResultData")]
pub(crate) struct FormValueIdResultData {
    #[welds(primary_key)]
    pub id: String,
}

impl OdbcSupportedType for FormValueIdResultData {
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
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "enumValueResultData")]
pub(crate) struct EnumValueResultData {
    #[welds(primary_key)]
    pub id: String,
    pub enum_id: String,
    pub option: String,
}

impl OdbcSupportedType for EnumValueResultData {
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
                    this.enum_id = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                3 => {
                    this.option = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

// -- Values ----------------

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "enumOptionResultData")]
pub(crate) struct EnumOptionResultData {
    #[welds(primary_key)]
    pub id: String,
    pub option: String,
}

impl OdbcSupportedType for EnumOptionResultData {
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
                    this.option = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "textValueResultData")]
pub(crate) struct TextValueResultData {
    #[welds(primary_key)]
    pub id: String,
    pub value: Option<String>,
}

impl OdbcSupportedType for TextValueResultData {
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
                    this.value = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "numberValueResultData")]
pub(crate) struct NumberValueResultData {
    #[welds(primary_key)]
    pub id: String,
    pub value: Option<f64>,
}

impl OdbcSupportedType for NumberValueResultData {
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
                    this.value = Some(cursor.get_data::<f64>(i as u16)?.unwrap());
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "datetimeValueResultData")]
pub(crate) struct DatetimeValueResultData {
    #[welds(primary_key)]
    pub id: String,
    pub timestamp: Option<NaiveDateTime>,
}

impl OdbcSupportedType for DatetimeValueResultData {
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
                    let ts = cursor
                        .get_data::<odbc::ffi::SQL_TIMESTAMP_STRUCT>(i as u16)?
                        .unwrap();
                    this.timestamp = Some(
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
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "booleanValueResultData")]
pub(crate) struct BooleanValueResultData {
    #[welds(primary_key)]
    pub id: String,
    pub value: Option<bool>,
}

impl OdbcSupportedType for BooleanValueResultData {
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
                    this.value = Some(cursor.get_data::<bool>(i as u16)?.unwrap());
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}
