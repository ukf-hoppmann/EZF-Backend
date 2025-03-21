use chrono::NaiveDateTime;
use welds::prelude::*;

#[derive(Debug, Clone, WeldsModel, sqlx::FromRow)]
#[welds(table = "patient_identifiers")]
pub(crate) struct DBPatIdentifier {
    #[welds(primary_key)]
    pub id: String,
    pub patient_id: Option<String>,
    #[welds(rename = "type")]
    pub type_str: Option<String>,
    pub value: Option<String>,
    pub created_at: NaiveDateTime,
    pub created_by: Option<String>,
}
