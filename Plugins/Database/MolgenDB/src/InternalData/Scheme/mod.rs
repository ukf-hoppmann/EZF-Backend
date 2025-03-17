use chrono::NaiveDateTime;
use welds::WeldsModel;

#[derive(Debug, WeldsModel)]
#[welds(table = "patientListResult")]
pub(crate) struct PatientListDataResult {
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
