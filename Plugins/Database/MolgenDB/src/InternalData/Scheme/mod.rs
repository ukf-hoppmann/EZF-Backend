use chrono::NaiveDateTime;
use welds::WeldsModel;

#[derive(Debug, WeldsModel)]
#[welds(table = "singlePatientResult")]
pub(crate) struct SinglePatientResult {
    #[welds(primary_key)]
    pub id: String,
    pub patient_id: String,
}

#[derive(Debug, WeldsModel)]
#[welds(table = "patientListResult")]
pub(crate) struct PatientListResult {
    #[welds(primary_key)]
    pub id: String,
    pub identifier_id: String,
    pub identifier_type: Option<String>,
    pub identifier_value: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub sex: Option<String>,
    pub created: NaiveDateTime,
}

#[derive(Debug, WeldsModel)]
#[welds(table = "formListResultData")]
pub(crate) struct FormListResult {
    #[welds(primary_key)]
    pub id: String,
    pub form_id: String,
    pub form_name: String,
    pub form_position: i32,
}

#[derive(Debug, WeldsModel)]
#[welds(table = "fieldListResultData")]
pub(crate) struct FieldListResult {
    #[welds(primary_key)]
    pub id: String,
    pub field_name: String,
    pub field_type: String,
    pub field_manatory: bool,
    pub field_order: i32,
}

#[derive(Debug, WeldsModel)]
#[welds(table = "enumValueResultData")]
pub(crate) struct EnumOptionsResult {
    #[welds(primary_key)]
    pub id: String,
    pub enum_id: Option<String>,
    pub enum_option: String,
    pub position: i32,
    pub form_value_id: Option<String>,
}

#[derive(Debug, WeldsModel)]
#[welds(table = "formValuenResultData")]
pub(crate) struct FormValueResult {
    #[welds(primary_key)]
    pub id: String,
    pub enum_id: Option<String>,
    pub bool_value: Option<bool>,
    pub dtstart: Option<NaiveDateTime>,
    pub dtend: Option<NaiveDateTime>,
    pub float_value: Option<f32>,
    pub text_value: Option<String>,
}
