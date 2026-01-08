//! This module defines a set of data structures representing the result rows of various database queries,
//! along with implementations for extracting these structures from ODBC query results.
//!
//! # Overview
//!
//! Each struct corresponds to a specific result set returned by the database, typically representing a row
//! from a query or view. The structs are annotated with `#[derive(WeldsModel)]` and `#[welds(table = "...")]`
//! to integrate with the Welds ORM, and implement the `OdbcSupportedType` trait to enable extraction from
//! ODBC cursors.
//!
//! ## Structs
//!
//! - `TableRowCountResultData`: Represents a row containing a single counter value.
//! - `PatientResultData`: Contains patient ID and hospital ID.
//! - `PatientIdentifierListResultData`: Contains patient identifier information.
//! - `FormListResultData`: Contains form metadata such as ID, name, label, position, and active status.
//! - `FieldListResultData`: Contains field metadata including name, label, type, order, and active status.
//! - `EnumOptionsResultData`: Contains enumeration option data.
//! - `ProcessformByIdResultData`: Contains process form ID and position.
//! - `ProcessIdByProcessNameResultData`: Contains process ID by name.
//! - `_ProcessNameByProcessIdResultData`: Contains process name by ID.
//! - `FormIdByFormNameResultData`: Contains form ID by name.
//! - `FieldIdByFieldNameResultData`: Contains field ID by name.
//! - `ProcessValueIdResultData`, `ProcessValueIdByPatientIdResultData`, `ProcessValueIdByPatientIdAndProcessIdResultData`:
//!   Contain process value information including patient, process, step, active status, and creation timestamp.
//! - `ProcessValueIdsByProcessIdResultData`: Contains process value IDs and related patient information.
//! - `ProcessViewTableResultData`: Contains detailed process view information for forms and fields.
//! - `ProcessFieldsByFormsResultData`: Contains form and field metadata for process forms.
//! - `FormValueIdResultData`: Contains form value ID.
//! - `EnumValueResultData`: Contains enumeration value data.
//! - `EnumOptionResultData`: Contains enumeration option data.
//! - `TextValueResultData`, `NumberValueResultData`, `DatetimeValueResultData`, `BooleanValueResultData`:
//!   Contain value data for text, number, datetime, and boolean fields respectively.
//!
//! ## ODBC Extraction
//!
//! Each struct implements the `OdbcSupportedType` trait, providing an `extract_from_row` method that
//! extracts the struct's fields from an ODBC cursor row. This enables seamless mapping from database
//! query results to strongly-typed Rust structures.
//!
//! ## Dependencies
//!
//! - `chrono`: For date and datetime types.
//! - `odbc`: For ODBC database access and cursor handling.
//! - `welds`: For ORM integration.
//! - `Common::Database::Odbc::OdbcSupportedType`: Custom trait for ODBC row extraction.
//!
//! # Usage
//!
//! These structs are intended to be used as result types for database queries, enabling type-safe
//! access to query results and integration with the Welds ORM for further data manipulation.
use chrono::{NaiveDate, NaiveDateTime};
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
#[welds(table = "processNameByProcessIdResultData")]
pub(crate) struct _ProcessNameByProcessIdResultData {
    pub process_name: String,
}

impl OdbcSupportedType for _ProcessNameByProcessIdResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16,
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..(cols + 1) {
            match i {
                1 => {
                    this.process_name = cursor.get_data::<String>(i as u16)?.unwrap();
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
#[welds(table = "ProcessValueView")]
pub(crate) struct _ProcessValueViewResultData {
    pub created_by: String,
    pub process_id: String,
    #[welds(primary_key)]
    pub process_value_id: String,
    pub patientId: String,
    pub piz: String,
    pub firstname: String,
    pub lastname: String,
    pub date_of_birth: NaiveDate,
    pub sex: String,
    pub formPos: i32,
    pub formId: String,
    pub fieldPos: i32,
    pub fieldId: String,
    pub label: String,
    pub boolValue: Option<bool>,
    pub datetimeValue: Option<NaiveDateTime>,
    pub textValue: Option<String>,
    pub enumFieldId: Option<String>,
    pub enumValue: Option<String>,
    pub enumValueId: Option<String>,
}

impl OdbcSupportedType for _ProcessValueViewResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16,
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..(cols + 1) {
            match i {
                1 => {
                    this.created_by = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                2 => {
                    this.process_id = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                3 => {
                    this.process_value_id = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                4 => {
                    this.patientId = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                5 => {
                    this.piz = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                6 => {
                    this.firstname = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                7 => {
                    this.lastname = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                8 => {
                    this.date_of_birth = NaiveDate::parse_from_str(
                        &cursor.get_data::<String>(i as u16)?.unwrap(),
                        "%Y-%m-%d",
                    )
                    .unwrap_or_default();
                }
                9 => {
                    this.sex = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                10 => {
                    this.formPos = cursor.get_data::<i32>(i as u16)?.unwrap();
                }
                11 => {
                    this.formId = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                12 => {
                    this.fieldPos = cursor.get_data::<i32>(i as u16)?.unwrap();
                }
                13 => {
                    this.fieldId = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                14 => {
                    this.label = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                15 => {
                    this.boolValue = Some(cursor.get_data::<bool>(i as u16)?.unwrap());
                }
                16 => {
                    this.datetimeValue = Some(
                        NaiveDateTime::parse_from_str(
                            &cursor.get_data::<String>(i as u16)?.unwrap(),
                            "%Y-%m-%d:%H:%M:%S%.f",
                        )
                        .unwrap_or_default(),
                    );
                }
                17 => {
                    this.textValue = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                18 => {
                    this.enumFieldId = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                19 => {
                    this.enumValue = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                20 => {
                    this.enumValueId = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

////////////////////////////////////////////////////////////////////

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "processValueIdsByProcessIdResultData")]
pub(crate) struct ProcessValueIdsByProcessIdResultData {
    #[welds(primary_key)]
    pub procvalueId: String,
    pub patient_id: String,
    pub process_id: String,
    pub created_by: String,
    pub id: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub primary_hospital_id: Option<String>,
    pub date_of_birth: Option<NaiveDate>,
    pub sex: Option<String>,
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
                    this.procvalueId = cursor.get_data::<String>(i as u16)?.unwrap();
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
                5 => {
                    this.id = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                6 => {
                    this.first_name = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                7 => {
                    this.last_name = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                8 => {
                    this.primary_hospital_id = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                9 => {
                    this.date_of_birth = Some(
                        NaiveDate::parse_from_str(
                            &cursor.get_data::<String>(i as u16)?.unwrap(),
                            "%Y-%m-%d",
                        )
                        .unwrap_or_default(),
                    );
                }
                10 => {
                    this.sex = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "processViewTableResultData")]
pub(crate) struct ProcessViewTableResultData {
    #[welds(primary_key)]
    pub processValueId: String,
    pub patientId: String,
    pub formposition: i32,
    pub formId: String,
    pub form_label: String,
    pub text_value_id: String,
    pub text_field_id: String,
    pub text_label: Option<String>,
    pub text_value: Option<String>,
    pub bool_value_id: String,
    pub bool_field_id: String,
    pub bool_label: Option<String>,
    pub bool_value: Option<bool>,
    pub date_value_id: String,
    pub date_field_id: String,
    pub date_label: Option<String>,
    pub date_value: Option<NaiveDateTime>,
    pub number_value_id: String,
    pub number_field_id: String,
    pub number_label: Option<String>,
    pub number_value: Option<f64>,
    pub enum_value_id: String,
    pub enum_field_id: String,
    pub enum_label: Option<String>,
    pub enum_value: Option<String>,
}

impl OdbcSupportedType for ProcessViewTableResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16,
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..(cols + 1) {
            match i {
                1 => {
                    this.patientId = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                2 => {
                    this.formposition = cursor.get_data::<i32>(i as u16)?.unwrap();
                }
                3 => {
                    this.formId = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                4 => {
                    this.form_label = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "processFieldsByFormsResultData")]
pub(crate) struct ProcessFieldsByFormsResultData {
    #[welds(primary_key)]
    pub form_id: String,
    pub form_name: String,
    pub form_label: String,
    pub form_position: i32,
    pub active: bool,
    pub field_id: String,
    pub field_name: String,
    pub field_abbreviation: String,
    pub field_label: String,
    pub field_type: String,
    pub field_mandatory: bool,
    pub field_order: i32,
    pub fieldactive: bool,
}

impl OdbcSupportedType for ProcessFieldsByFormsResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16,
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..(cols + 1) {
            match i {
                1 => {
                    this.form_id = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                2 => {
                    this.form_name = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                3 => {
                    this.form_label = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                4 => {
                    this.form_position = cursor.get_data::<i32>(i as u16)?.unwrap();
                }
                5 => {
                    this.active = cursor.get_data::<bool>(i as u16)?.unwrap();
                }
                6 => {
                    this.field_id = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                7 => {
                    this.field_name = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                8 => {
                    this.field_abbreviation = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                9 => {
                    this.field_label = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                10 => {
                    this.field_type = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                11 => {
                    this.field_mandatory = cursor.get_data::<bool>(i as u16)?.unwrap();
                }
                12 => {
                    this.field_order = cursor.get_data::<i32>(i as u16)?.unwrap();
                }
                13 => {
                    this.fieldactive = cursor.get_data::<bool>(i as u16)?.unwrap();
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
