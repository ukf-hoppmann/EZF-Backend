/// Imports `NaiveDate` and `NaiveDateTime` types from the `chrono` crate for handling date and datetime values without timezone information.
use chrono::{NaiveDate, NaiveDateTime};
use welds::prelude::*;

#[derive(Debug, Clone, WeldsModel, sqlx::FromRow)]
#[welds(table = "patients")]
pub(crate) struct DBPatient {
    #[welds(primary_key)]
    pub id: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub primary_hospital_id: Option<String>,
    pub date_of_birth: Option<NaiveDate>,
    pub sex: Option<String>,
    pub created_at: NaiveDateTime,
    pub created_by: String,
}
