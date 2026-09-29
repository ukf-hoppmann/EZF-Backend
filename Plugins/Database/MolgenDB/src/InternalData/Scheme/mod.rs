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
