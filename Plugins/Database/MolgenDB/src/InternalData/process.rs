use chrono::NaiveDateTime;
use welds::WeldsModel;

#[derive(Debug, Clone, WeldsModel, sqlx::FromRow)]
#[welds(table = "processes")]
pub(crate) struct DBProcess {
    #[welds(primary_key)]
    pub id: String,
    pub process_name: Option<String>,
    pub active: Option<bool>,
    pub created_by: String,
    pub created_at: NaiveDateTime,
}
