/// Represents a row from the `ProcessLabelView` table, containing process label information
/// associated with a patient and form field.
///
/// # Fields
/// - `process_value_id`: The unique identifier for the process value (primary key).
/// - `created_by`: The user who created the process value.
/// - `process_id`: The identifier of the process.
/// - `patientId`: The identifier of the patient.
/// - `piz`: The patient identification number.
/// - `firstname`: The patient's first name.
/// - `lastname`: The patient's last name.
/// - `date_of_birth`: The patient's date of birth.
/// - `sex`: The patient's sex.
/// - `formPos`: The position of the form.
/// - `formId`: The identifier of the form.
/// - `fieldPos`: The position of the field within the form.
/// - `fieldId`: The identifier of the field.
/// - `label`: The label associated with the process value.
use chrono::{NaiveDate, NaiveDateTime};
use odbc::safe::AutocommitMode;
use std::error::Error;
use welds::WeldsModel;
use Common::Database::Odbc::OdbcSupportedType;

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "ProcessLabelView")]
pub(crate) struct _ProcessLabelViewResultData {
    #[welds(primary_key)]
    pub process_value_id: String,
    pub created_by: String,
    pub process_id: String,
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
}

impl OdbcSupportedType for _ProcessLabelViewResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16,
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..(cols + 1) {
            match i {
                1 => {
                    this.process_value_id = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                2 => {
                    this.created_by = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                3 => {
                    this.process_id = cursor.get_data::<String>(i as u16)?.unwrap();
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
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "ProcessValueView")]
pub(crate) struct ProcessValueViewResultData {
    #[welds(primary_key)]
    pub process_value_id: String,
    pub created_by: String,
    pub process_id: String,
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
    pub enumValue: Option<String>,
}

impl OdbcSupportedType for ProcessValueViewResultData {
    fn extract_from_row<'a, 'con, S, AC: AutocommitMode>(
        cursor: &mut odbc::Cursor<'a, 'con, 'con, S, AC>,
        cols: i16,
    ) -> anyhow::Result<Self, Box<dyn Error>> {
        let mut this = Self::default();
        for i in 1..(cols + 1) {
            match i {
                1 => {
                    this.process_value_id = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                2 => {
                    this.created_by = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                3 => {
                    this.process_id = cursor.get_data::<String>(i as u16)?.unwrap();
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
                    this.enumValue = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}
