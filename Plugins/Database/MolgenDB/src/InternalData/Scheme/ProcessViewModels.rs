/// Represents the result data for the `ProcessLabelView` table.
///
/// Fields:
/// - `process_value_id`: Primary key identifier for the process value.
/// - `created_by`: User who created the entry.
/// - `process_id`: Identifier for the process.
/// - `patientId`: Identifier for the patient.
/// - `piz`: Patient identification number.
/// - `firstname`: Patient's first name.
/// - `lastname`: Patient's last name.
/// - `date_of_birth`: Patient's date of birth.
/// - `sex`: Patient's sex.
/// - `formPos`: Position of the form.
/// - `formId`: Identifier for the form.
/// - `fieldPos`: Position of the field.
/// - `fieldId`: Identifier for the field.
/// - `label`: Label associated with the process value.
use chrono::{NaiveDate, NaiveDateTime};
use odbc::safe::AutocommitMode;
use std::error::Error;
use welds::WeldsModel;
use Common::Database::Odbc::OdbcSupportedType;

////////////////////////////////////////////////////////////////////
///
#[derive(Default, Debug, WeldsModel)]
#[welds(table = "processValueIdsByProcessIdResultData")]
pub(crate) struct _ProcessValueIdsByProcessIdResultData {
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

impl OdbcSupportedType for _ProcessValueIdsByProcessIdResultData {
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
pub(crate) struct _ProcessViewTableResultData {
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

impl OdbcSupportedType for _ProcessViewTableResultData {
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
pub(crate) struct _ProcessFieldsByFormsResultData {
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

impl OdbcSupportedType for _ProcessFieldsByFormsResultData {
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
#[welds(table = "ProcessViewTableCount")]
pub(crate) struct ProcessViewTableCountResultData {
    #[welds(primary_key)]
    pub tableCount: i32,
}

#[derive(Default, Debug, WeldsModel)]
#[welds(table = "ProcessLabelView")]
pub(crate) struct _ProcessLabelViewResultData {
    #[welds(primary_key)]
    pub process_value_id: String,
    pub created_by: String,
    pub process_id: String,
    pub patientId: String,
    pub primary_hospital_id: String,
    pub first_name: String,
    pub last_name: String,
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
                    this.primary_hospital_id = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                6 => {
                    this.first_name = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                7 => {
                    this.last_name = cursor.get_data::<String>(i as u16)?.unwrap();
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
    pub primary_hospital_id: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub date_of_birth: Option<NaiveDate>,
    pub sex: Option<String>,
    pub formId: String,
    pub formPos: i32,
    pub formLabel: String,
    pub fieldId: String,
    pub fieldPos: i32,
    pub fieldLabel: String,
    pub fieldName: String,
    pub fieldAbbreviation: String,
    pub fieldType: String,
    pub fieldMandatory: bool,
    pub fieldActive: bool,
    pub boolValue: Option<bool>,
    pub datetimeValue: Option<NaiveDateTime>,
    pub textValue: Option<String>,
    pub numberValue: Option<f64>,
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
                    this.primary_hospital_id = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                6 => {
                    this.first_name = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                7 => {
                    this.last_name = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                8 => {
                    this.date_of_birth = Some(
                        NaiveDate::parse_from_str(
                            &cursor.get_data::<String>(i as u16)?.unwrap(),
                            "%Y-%m-%d",
                        )
                        .unwrap_or_default(),
                    );
                }
                9 => {
                    this.sex = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                10 => {
                    this.formId = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                11 => {
                    this.formPos = cursor.get_data::<i32>(i as u16)?.unwrap();
                }
                12 => {
                    this.formLabel = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                13 => {
                    this.fieldId = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                14 => {
                    this.fieldPos = cursor.get_data::<i32>(i as u16)?.unwrap();
                }
                15 => {
                    this.fieldLabel = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                16 => {
                    this.fieldName = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                17 => {
                    this.fieldAbbreviation = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                18 => {
                    this.fieldType = cursor.get_data::<String>(i as u16)?.unwrap();
                }
                19 => {
                    this.fieldMandatory = cursor.get_data::<bool>(i as u16)?.unwrap();
                }
                20 => {
                    this.fieldActive = cursor.get_data::<bool>(i as u16)?.unwrap();
                }
                21 => {
                    this.boolValue = Some(cursor.get_data::<bool>(i as u16)?.unwrap());
                }
                22 => {
                    this.datetimeValue = Some(
                        NaiveDateTime::parse_from_str(
                            &cursor.get_data::<String>(i as u16)?.unwrap(),
                            "%Y-%m-%d:%H:%M:%S%.f",
                        )
                        .unwrap_or_default(),
                    );
                }
                23 => {
                    this.textValue = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                24 => {
                    this.numberValue = Some(cursor.get_data::<f64>(i as u16)?.unwrap());
                }
                25 => {
                    this.enumValue = Some(cursor.get_data::<String>(i as u16)?.unwrap());
                }
                _ => unreachable!(),
            }
        }

        Ok(this)
    }
}
