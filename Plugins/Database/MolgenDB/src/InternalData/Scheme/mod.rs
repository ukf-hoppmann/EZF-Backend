use std::error::Error;

/// Represents a date and time without timezone information.
///
/// `NaiveDateTime` is part of the `chrono` crate and is used to handle
/// date and time values that are not associated with any specific timezone.
/// It is useful for storing and manipulating timestamps in a timezone-agnostic way,
/// such as those retrieved from databases or used in internal data processing.
///
/// # Examples
///
/// ```
/// use chrono::NaiveDateTime;
///
/// let dt = NaiveDateTime::parse_from_str("2024-06-01 12:34:56", "%Y-%m-%d %H:%M:%S").unwrap();
/// println!("{}", dt);
/// ```
use chrono::NaiveDateTime;
use odbc::safe::AutocommitMode;
use welds::WeldsModel;
use Common::Database::Odbc::OdbcSupportedType;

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

#[derive(Debug, WeldsModel)]
#[welds(table = "patientIdentifierResultData")]
pub(crate) struct PatientIdentifierResultData {
    #[welds(primary_key)]
    pub patientId: String,
}

#[derive(Debug, WeldsModel)]
#[welds(table = "patientIdentifierListResultData")]
pub(crate) struct PatientIdentifierListResultData {
    #[welds(primary_key)]
    pub id: String,
    pub identifier_type: Option<String>,
    pub identifier_value: Option<String>,
}

#[derive(Debug, WeldsModel)]
#[welds(table = "formListResultData")]
pub(crate) struct FormListResultData {
    #[welds(primary_key)]
    pub id: String,
    pub form_id: String,
    pub form_name: String,
    pub form_position: i32,
}

#[derive(Debug, WeldsModel)]
#[welds(table = "fieldListResultData")]
pub(crate) struct FieldListResultData {
    #[welds(primary_key)]
    pub id: String,
    pub field_name: String,
    pub field_type: String,
    pub field_manatory: bool,
    pub field_order: i32,
}

#[derive(Debug, WeldsModel)]
#[welds(table = "enumOptionsResultData")]
pub(crate) struct EnumOptionsResultData {
    #[welds(primary_key)]
    pub id: String,
    pub enum_option: String,
    pub position: i32,
}

#[derive(Debug, WeldsModel)]
#[welds(table = "processIdByProcessNameResultData")]
pub(crate) struct ProcessIdByProcessNameResultData {
    #[welds(primary_key)]
    pub id: String,
}

#[derive(Debug, WeldsModel)]
#[welds(table = "formIdByFormNameResultData")]
pub(crate) struct FormIdByFormNameResultData {
    #[welds(primary_key)]
    pub id: String,
}

#[derive(Debug, WeldsModel)]
#[welds(table = "fieldIdByFieldNameResultData")]
pub(crate) struct FieldIdByFieldNameResultData {
    #[welds(primary_key)]
    pub id: String,
}

#[derive(Debug, WeldsModel)]
#[welds(table = "processValueIdResultData")]
pub(crate) struct ProcessValueIdResultData {
    #[welds(primary_key)]
    pub id: String,
    pub patientId: String,
    pub processId: String,
    pub createdAt: NaiveDateTime,
    pub currentstep: i32,
}

#[derive(Debug, WeldsModel)]
#[welds(table = "processValueIdByPatientIdResultData")]
pub(crate) struct ProcessValueIdByPatientIdResultData {
    #[welds(primary_key)]
    pub id: String,
    pub patientId: String,
    pub processId: String,
    pub createdAt: NaiveDateTime,
}

#[derive(Debug, WeldsModel)]
#[welds(table = "processValueIdByPatientAndProcessIdResultData")]
pub(crate) struct ProcessValueIdByPatientIdAndProcessIdResultData {
    #[welds(primary_key)]
    pub id: String,
    pub patientId: String,
    pub processId: String,
    pub currentStep: i32,
    pub createdAt: NaiveDateTime,
}

#[derive(Debug, WeldsModel)]
#[welds(table = "formValueIdResultData")]
pub(crate) struct FormValueIdResultData {
    #[welds(primary_key)]
    pub id: String,
}

#[derive(Debug, WeldsModel)]
#[welds(table = "enumValueResultData")]
pub(crate) struct EnumValueResultData {
    #[welds(primary_key)]
    pub id: String,
    pub enum_id: String,
    pub option: String,
}

// -- Values ----------------

#[derive(Debug, WeldsModel)]
#[welds(table = "enumOptionResultData")]
pub(crate) struct EnumOptionResultData {
    #[welds(primary_key)]
    pub id: String,
    pub option: String,
}

#[derive(Debug, WeldsModel)]
#[welds(table = "textValueResultData")]
pub(crate) struct TextValueResultData {
    #[welds(primary_key)]
    pub id: String,
    pub value: Option<String>,
}

#[derive(Debug, WeldsModel)]
#[welds(table = "numberValueResultData")]
pub(crate) struct NumberValueResultData {
    #[welds(primary_key)]
    pub id: String,
    pub value: Option<f64>,
}

#[derive(Debug, WeldsModel)]
#[welds(table = "datetimeValueResultData")]
pub(crate) struct DatetimeValueResultData {
    #[welds(primary_key)]
    pub id: String,
    pub timestamp: Option<NaiveDateTime>,
}

#[derive(Debug, WeldsModel)]
#[welds(table = "booleanValueResultData")]
pub(crate) struct BooleanValueResultData {
    #[welds(primary_key)]
    pub id: String,
    pub value: Option<bool>,
}
