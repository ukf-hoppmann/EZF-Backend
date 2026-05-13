//! This module defines a set of data structures representing the result rows of various database queries
//! for the MolgenDB internal data scheme. Each struct corresponds to a specific query result and is
//! annotated for use with the `welds` ORM and ODBC extraction. The structs implement the `OdbcSupportedType`
//! trait, providing a method to extract their fields from ODBC cursor rows. The data types include
//! representations for patients, forms, fields, options, processes, and various value types (text, number,
//! datetime, boolean, etc.).
//!
//! # Modules
//! - `ProcessViewModels`: Contains view models related to processes.
//! - `PatientViewModel`: Contains view models related to patients.
//!
//! # Structs
//! - `AggregatedPatientCountResultData`: Represents the total count of aggregated patients.
//! - `PatientResultData`: Represents a patient with an ID and hospital ID.
//! - `PatientIdentifierListResultData`: Represents a list of patient identifiers.
//! - `FormListByFormIdResultData`: Represents a form with its details by form ID.
//! - `FormListByProcessIdResultData`: Represents a form with its details by process ID.
//! - `FieldListResultData`: Represents a field with its details.
//! - `EnumOptionsResultData`: Represents an enum option for a field.
//! - `FieldOptionResultData`: Represents a field option.
//! - `FieldOptionsResultData`: Represents a list of field options.
//! - `_FieldOptionsByFormIdResultData`: Represents field options by form ID.
//! - `ProcessformByIdResultData`: Represents a process form by its ID.
//! - `ProcessIdByProcessNameResultData`: Represents a process ID by its name.
//! - `FormIdByFormNameResultData`: Represents a form ID by its name.
//! - `FormIdByFormValueIdResultData`: Represents a form ID by its value ID.
//! - `FieldIdResultData`: Represents a field ID.
//! - `ProcessValueIdResultData`: Represents a process value with details.
//! - `ProcessValueIdByPatientIdResultData`: Represents a process value by patient ID.
//! - `ProcessValueIdByPatientIdAndProcessIdResultData`: Represents a process value by patient and process ID.
//! - `FormValueIdResultData`: Represents a form value with creation and change metadata.
//! - `EnumOptionResultData`: Represents an enum option value.
//! - `ChildFormValueResultData`: Represents a child form value relationship.
//! - `TextValueResultData`: Represents a text value.
//! - `NumberValueResultData`: Represents a numeric value.
//! - `DatetimeValueResultData`: Represents a datetime value.
//! - `BooleanValueResultData`: Represents a boolean value.
//!
//! # Usage
//! These structs are intended to be used as models for database query results, enabling type-safe
//! extraction of data from ODBC cursors and integration with the `welds` ORM for Rust.
pub(crate) mod ProcessViewModels;
pub(crate) mod PatientViewModel;

use chrono::NaiveDateTime;
use odbc::safe::AutocommitMode;
use std::error::Error;
use welds::WeldsModel;
use Common::Database::Odbc::OdbcSupportedType;

#[derive(Default, Debug, Clone, WeldsModel)]
#[welds(table = "aggregatedPatientCount")]
pub(crate) struct AggregatedPatientCountResultData {
    #[welds(primary_key)]
    pub totalCount: i32,
}

impl OdbcSupportedType for AggregatedPatientCountResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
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

// #[derive(Default, Debug, Clone, WeldsModel)]
// #[welds(table = "aggregatedPatients")]
// pub(crate) struct AggregatedPatientsResultData {
//     #[welds(primary_key)]
//     pub resultJson: String,
// }

// impl OdbcSupportedType for AggregatedPatientsResultData {
//     fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
//         cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
//         cols: i16
//     ) -> anyhow::Result<Self, Box<dyn Error>> {
//         let mut this = Self::default();
//         for i in 1..cols + 1 {
//             match i {
//                 1 => {
//                     this.resultJson = cursor.get_data::<String>(i as u16)?.unwrap();
//                 }
//                 _ => unreachable!(),
//             }
//         }

//         Ok(this)
//     }
// }

#[derive(Default, Debug, Clone, WeldsModel)]
#[welds(table = "patientResultData")]
pub(crate) struct PatientResultData {
    #[welds(primary_key)]
    pub id: String,
    pub hospital_id: String,
}

impl OdbcSupportedType for PatientResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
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

#[derive(Default, Debug, Clone, WeldsModel)]
#[welds(table = "patientIdentifierListResultData")]
pub(crate) struct PatientIdentifierListResultData {
    pub id: Option<String>,
    pub identifier_type: Option<String>,
    pub identifier_value: Option<String>,
}

impl OdbcSupportedType for PatientIdentifierListResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
            match i {
                1 => {
                    this.id = Some(cursor.get_data::<String>(i as u16)?.unwrap());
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

#[derive(Default, Debug, Clone, WeldsModel)]
#[welds(table = "formListByFormIdResultData")]
pub(crate) struct FormListByFormIdResultData {
    #[welds(primary_key)]
    pub id: String,
    pub form_name: String,
    pub form_label: String,
    pub active: bool,
    pub initialCreatedAt: Option<NaiveDateTime>,
}

impl OdbcSupportedType for FormListByFormIdResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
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
                5 => {
                    let ts = cursor.get_data::<odbc::ffi::SQL_TIMESTAMP_STRUCT>(i as u16)?.unwrap();
                    this.initialCreatedAt = Some(
                        chrono::NaiveDate
                            ::from_ymd_opt(ts.year as i32, ts.month as u32, ts.day as u32)
                            .unwrap()
                            .and_hms_micro_opt(
                                ts.hour as u32,
                                ts.minute as u32,
                                ts.second as u32,
                                ts.fraction as u32
                            )
                            .unwrap()
                    );
                }

                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, Clone, WeldsModel)]
#[welds(table = "formListByProcessIdResultData")]
pub(crate) struct FormListByProcessIdResultData {
    #[welds(primary_key)]
    pub id: String,
    pub form_id: String,
    pub form_name: String,
    pub form_label: String,
    pub form_position: i32,
    pub active: bool,
    pub initialCreatedAt: Option<NaiveDateTime>,
}

impl OdbcSupportedType for FormListByProcessIdResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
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
                7 => {
                    let ts = cursor.get_data::<odbc::ffi::SQL_TIMESTAMP_STRUCT>(i as u16)?.unwrap();
                    this.initialCreatedAt = Some(
                        chrono::NaiveDate
                            ::from_ymd_opt(ts.year as i32, ts.month as u32, ts.day as u32)
                            .unwrap()
                            .and_hms_micro_opt(
                                ts.hour as u32,
                                ts.minute as u32,
                                ts.second as u32,
                                ts.fraction as u32
                            )
                            .unwrap()
                    );
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, Clone, WeldsModel)]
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
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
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

#[derive(Default, Debug, Clone, WeldsModel)]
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
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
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

#[derive(Default, Debug, Clone, WeldsModel)]
#[welds(table = "formfieldOptionsResultData")]
pub(crate) struct FormFieldOptionsResultData {
    #[welds(primary_key)]
    pub id: String,
    pub option: String,
    pub fieldId: String,
    pub formFieldId: String,
}

impl OdbcSupportedType for FormFieldOptionsResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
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

#[derive(Default, Debug, Clone, WeldsModel)]
#[welds(table = "fieldOptionsResultData")]
pub(crate) struct FieldOptionsResultData {
    #[welds(primary_key)]
    pub id: String,
    pub option_name: String,
    pub value: Option<String>,
    pub active: bool,
}

impl OdbcSupportedType for FieldOptionsResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
            match i {
                1 => {
                    this.id = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                2 => {
                    this.option_name = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                3 => {
                    this.value = Some(cursor.get_data::<String>(i as u16)?.unwrap());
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

#[derive(Default, Debug, Clone, WeldsModel)]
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
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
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

#[derive(Default, Debug, Clone, WeldsModel)]
#[welds(table = "processformByIdResultData")]
pub(crate) struct ProcessformByIdResultData {
    #[welds(primary_key)]
    pub id: String,
    pub form_position: i32,
}

impl OdbcSupportedType for ProcessformByIdResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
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

#[derive(Default, Debug, Clone, WeldsModel)]
#[welds(table = "processIdByProcessNameResultData")]
pub(crate) struct ProcessIdByProcessNameResultData {
    #[welds(primary_key)]
    pub id: String,
}

impl OdbcSupportedType for ProcessIdByProcessNameResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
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

#[derive(Default, Debug, Clone, WeldsModel)]
#[welds(table = "formIdResultData")]
pub(crate) struct FormIdResultData {
    #[welds(primary_key)]
    pub formId: String,
}

impl OdbcSupportedType for FormIdResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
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

#[derive(Default, Debug, Clone, WeldsModel)]
#[welds(table = "fieldIdResultData")]
pub(crate) struct FieldIdResultData {
    #[welds(primary_key)]
    pub fieldId: String,
}

impl OdbcSupportedType for FieldIdResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
            match i {
                1 => {
                    this.fieldId = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, Clone, WeldsModel)]
#[welds(table = "processValueIdResultData")]
pub(crate) struct ProcessValueIdResultData {
    #[welds(primary_key)]
    pub id: String,
    pub patientId: String,
    pub processId: String,
    pub currentStep: i32,
    pub active: bool,
    pub createdAt: NaiveDateTime,
    pub initialCreatedAt: Option<NaiveDateTime>,
}

impl OdbcSupportedType for ProcessValueIdResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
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
                    let ts = cursor.get_data::<odbc::ffi::SQL_TIMESTAMP_STRUCT>(i as u16)?.unwrap();
                    this.createdAt = chrono::NaiveDate
                        ::from_ymd_opt(ts.year as i32, ts.month as u32, ts.day as u32)
                        .unwrap()
                        .and_hms_micro_opt(
                            ts.hour as u32,
                            ts.minute as u32,
                            ts.second as u32,
                            ts.fraction as u32
                        )
                        .unwrap();
                }
                7 => {
                    let ts = cursor.get_data::<odbc::ffi::SQL_TIMESTAMP_STRUCT>(i as u16)?.unwrap();
                    this.initialCreatedAt = Some(
                        chrono::NaiveDate
                            ::from_ymd_opt(ts.year as i32, ts.month as u32, ts.day as u32)
                            .unwrap()
                            .and_hms_micro_opt(
                                ts.hour as u32,
                                ts.minute as u32,
                                ts.second as u32,
                                ts.fraction as u32
                            )
                            .unwrap()
                    );
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, Clone, WeldsModel)]
#[welds(table = "processValueIdByPatientIdResultData")]
pub(crate) struct ProcessValueIdByPatientIdResultData {
    #[welds(primary_key)]
    pub id: String,
    pub patientId: String,
    pub processId: String,
    pub currentStep: i32,
    pub active: bool,
    pub createdAt: NaiveDateTime,
    pub initialCreatedAt: Option<NaiveDateTime>,
}

impl OdbcSupportedType for ProcessValueIdByPatientIdResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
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
                    let ts = cursor.get_data::<odbc::ffi::SQL_TIMESTAMP_STRUCT>(i as u16)?.unwrap();
                    this.createdAt = chrono::NaiveDate
                        ::from_ymd_opt(ts.year as i32, ts.month as u32, ts.day as u32)
                        .unwrap()
                        .and_hms_micro_opt(
                            ts.hour as u32,
                            ts.minute as u32,
                            ts.second as u32,
                            ts.fraction as u32
                        )
                        .unwrap();
                }
                7 => {
                    let ts = cursor.get_data::<odbc::ffi::SQL_TIMESTAMP_STRUCT>(i as u16)?.unwrap();
                    this.initialCreatedAt = Some(
                        chrono::NaiveDate
                            ::from_ymd_opt(ts.year as i32, ts.month as u32, ts.day as u32)
                            .unwrap()
                            .and_hms_micro_opt(
                                ts.hour as u32,
                                ts.minute as u32,
                                ts.second as u32,
                                ts.fraction as u32
                            )
                            .unwrap()
                    );
                }

                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, Clone, WeldsModel)]
#[welds(table = "processValueIdByPatientAndProcessIdResultData")]
pub(crate) struct ProcessValueIdByPatientIdAndProcessIdResultData {
    #[welds(primary_key)]
    pub id: String,
    pub patientId: String,
    pub processId: String,
    pub currentStep: i32,
    pub active: bool,
    pub createdAt: NaiveDateTime,
    pub initialCreatedAt: Option<NaiveDateTime>,
}

impl OdbcSupportedType for ProcessValueIdByPatientIdAndProcessIdResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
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
                    let ts = cursor.get_data::<odbc::ffi::SQL_TIMESTAMP_STRUCT>(i as u16)?.unwrap();
                    this.createdAt = chrono::NaiveDate
                        ::from_ymd_opt(ts.year as i32, ts.month as u32, ts.day as u32)
                        .unwrap()
                        .and_hms_micro_opt(
                            ts.hour as u32,
                            ts.minute as u32,
                            ts.second as u32,
                            ts.fraction as u32
                        )
                        .unwrap();
                }
                7 => {
                    let ts = cursor.get_data::<odbc::ffi::SQL_TIMESTAMP_STRUCT>(i as u16)?.unwrap();
                    this.initialCreatedAt = Some(
                        chrono::NaiveDate
                            ::from_ymd_opt(ts.year as i32, ts.month as u32, ts.day as u32)
                            .unwrap()
                            .and_hms_micro_opt(
                                ts.hour as u32,
                                ts.minute as u32,
                                ts.second as u32,
                                ts.fraction as u32
                            )
                            .unwrap()
                    );
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}
#[derive(Default, Debug, Clone, WeldsModel)]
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
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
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

#[derive(Default, Debug, Clone, WeldsModel)]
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
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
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

#[derive(Default, Debug, Clone, WeldsModel)]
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
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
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

#[derive(Default, Debug, Clone, WeldsModel)]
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
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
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

#[derive(Default, Debug, Clone, WeldsModel)]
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
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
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

#[derive(Default, Debug, Clone, WeldsModel)]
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
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
            match i {
                1 => {
                    this.id = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                2 => {
                    let ts = cursor.get_data::<odbc::ffi::SQL_TIMESTAMP_STRUCT>(i as u16)?.unwrap();
                    this.timestamp = Some(
                        chrono::NaiveDate
                            ::from_ymd_opt(ts.year as i32, ts.month as u32, ts.day as u32)
                            .unwrap()
                            .and_hms_micro_opt(
                                ts.hour as u32,
                                ts.minute as u32,
                                ts.second as u32,
                                ts.fraction as u32
                            )
                            .unwrap()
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

#[derive(Default, Debug, Clone, WeldsModel)]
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
        cols: i16
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..cols + 1 {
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
