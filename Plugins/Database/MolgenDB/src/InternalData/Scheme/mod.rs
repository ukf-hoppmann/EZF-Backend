//! This module defines a set of data structures representing various result data types
//! used internally by the MolgenDB plugin for database operations. Each struct corresponds
//! to a specific table or query result and is annotated for use with the `welds` ORM.
//!
//! The structs implement the `OdbcSupportedType` trait, allowing them to be constructed
//! from ODBC cursor rows. This enables seamless mapping between database query results
//! and Rust types, supporting a variety of data types including strings, integers, booleans,
//! floating-point numbers, and timestamps (via `chrono::NaiveDateTime`).
//!
//! # Modules
//! - `ProcessViewModels`: Contains additional view models related to process handling.
//!
//! # Structs
//! - `TableRowCountResultData`: Represents a row count result.
//! - `PatientResultData`: Represents patient data with an ID and hospital ID.
//! - `PatientIdentifierListResultData`: Represents a list of patient identifiers.
//! - `FormListResultData`: Represents a list of forms with metadata.
//! - `FieldListResultData`: Represents a list of fields with metadata.
//! - `EnumOptionsResultData`: Represents enumeration options for fields.
//! - `FieldOptionsResultData`: Represents options for a field.
//! - `ProcessformByIdResultData`: Represents process form data by ID.
//! - `ProcessIdByProcessNameResultData`: Represents process ID lookup by name.
//! - `FormIdByFormNameResultData`: Represents form ID lookup by name.
//! - `FieldIdByFieldNameResultData`: Represents field ID lookup by name.
//! - `ProcessValueIdResultData`: Represents process value data with timestamps.
//! - `ProcessValueIdByPatientIdResultData`: Represents process value data filtered by patient ID.
//! - `ProcessValueIdByPatientIdAndProcessIdResultData`: Represents process value data filtered by patient and process ID.
//! - `FormValueIdResultData`: Represents form value data with creation and change timestamps.
//! - `EnumOptionResultData`: Represents enumeration option values.
//! - `ChildFormValueResultData`: Represents child form value relationships.
//! - `TextValueResultData`: Represents text value entries.
//! - `NumberValueResultData`: Represents numeric value entries.
//! - `DatetimeValueResultData`: Represents datetime value entries.
//! - `BooleanValueResultData`: Represents boolean value entries.
//!
//! # Usage
//! These structs are primarily used for mapping query results from the database to Rust types
//! for further processing within the application. The `extract_from_row` implementation for each
//! struct ensures correct extraction and conversion of column data from ODBC cursors.
//!
//! # Dependencies
//! - `chrono` for date and time handling.
//! - `odbc` for database connectivity and cursor management.
//! - `welds` for ORM mapping.
//! - `Common::Database::Odbc::OdbcSupportedType` for trait implementation.
//!
pub(crate) mod ProcessViewModels;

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
#[welds(table = "formListByFormIdResultData")]
pub(crate) struct FormListByFormIdResultData {
    #[welds(primary_key)]
    pub id: String,
    pub form_name: String,
    pub form_label: String,
    pub active: bool,
}

impl OdbcSupportedType for FormListByFormIdResultData {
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
                    this.form_name = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                3 => {
                    this.form_label = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                4 => {
                    this.active = cursor.get_data::<bool>(i as u16)?.unwrap();
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "formListByProcessIdResultData")]
pub(crate) struct FormListByProcessIdResultData {
    #[welds(primary_key)]
    pub id: String,
    pub form_id: String,
    pub form_name: String,
    pub form_label: String,
    pub form_position: i32,
    pub active: bool,
}

impl OdbcSupportedType for FormListByProcessIdResultData {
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
    pub field_mandatory: bool,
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
                    this.field_mandatory = cursor.get_data::<bool>(i as u16)?.unwrap();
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
    pub active: bool,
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
                4 => {
                    this.active = cursor.get_data::<bool>(i as u16)?.unwrap();
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "fieldOptionResultData")]
pub(crate) struct FieldOptionResultData {
    #[welds(primary_key)]
    pub id: String,
    pub option: String,
    pub fieldId: String,
    pub formFieldId: String,
}

impl OdbcSupportedType for FieldOptionResultData {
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
                3 => {
                    this.fieldId = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                4 => {
                    this.formFieldId = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "fieldOptionsByFieldIdResultData")]
pub(crate) struct FieldOptionsByFieldIdResultData {
    #[welds(primary_key)]
    pub id: String,
    pub field_id: String,
    pub option_name: String,
    pub active: bool,
}

impl OdbcSupportedType for FieldOptionsByFieldIdResultData {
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
                    this.field_id = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                3 => {
                    this.option_name = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                4 => {
                    this.active = cursor.get_data::<bool>(i as u16)?.unwrap();
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "fieldOptionsByFormIdResultData")]
pub(crate) struct _FieldOptionsByFormIdResultData {
    #[welds(primary_key)]
    pub id: String,
    pub field_id: String,
    pub option_name: String,
    pub active: bool,
}

impl OdbcSupportedType for _FieldOptionsByFormIdResultData {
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
                    this.field_id = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                3 => {
                    this.option_name = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                4 => {
                    this.active = cursor.get_data::<bool>(i as u16)?.unwrap();
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "processformByIdResultData")]
pub(crate) struct ProcessformByIdResultData {
    #[welds(primary_key)]
    pub id: String,
    pub form_position: i32,
}

impl OdbcSupportedType for ProcessformByIdResultData {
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
#[welds(table = "formIdByFormValueIdResultData")]
pub(crate) struct FormIdByFormValueIdResultData {
    #[welds(primary_key)]
    pub formId: String,
}

impl OdbcSupportedType for FormIdByFormValueIdResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16,
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..(cols + 1) {
            match i {
                1 => {
                    this.formId = cursor.get_data::<String>(i as u16)?.unwrap();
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
#[welds(table = "formValueIdResultData")]
pub(crate) struct FormValueIdResultData {
    #[welds(primary_key)]
    pub id: String,
    pub createdAt: NaiveDateTime,
    pub changedAt: NaiveDateTime,
    pub createdBy: String,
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

// -- Values ----------------

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "enumOptionResultData")]
pub(crate) struct EnumOptionResultData {
    #[welds(primary_key)]
    pub id: String,
    pub option: String,
    pub formValueId: String,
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
                3 => {
                    this.formValueId = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "childFormValueResultData")]
pub(crate) struct ChildFormValueResultData {
    #[welds(primary_key)]
    pub fieldId: String,
    pub formId: String,
    pub formValueId: String,
    pub childFormValueId: String,
}

impl OdbcSupportedType for ChildFormValueResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16,
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..(cols + 1) {
            match i {
                1 => {
                    this.fieldId = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                2 => {
                    this.formId = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                3 => {
                    this.formValueId = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                4 => {
                    this.childFormValueId = cursor.get_data::<String>(i as u16)?.unwrap();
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
    pub formValueId: String,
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
                3 => {
                    this.formValueId = cursor.get_data::<String>(i as u16)?.unwrap();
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
    pub formValueId: String,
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
                3 => {
                    this.formValueId = cursor.get_data::<String>(i as u16)?.unwrap();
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
    pub formValueId: String,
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
                3 => {
                    this.formValueId = cursor.get_data::<String>(i as u16)?.unwrap();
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
    pub formValueId: String,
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
                3 => {
                    this.formValueId = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}
