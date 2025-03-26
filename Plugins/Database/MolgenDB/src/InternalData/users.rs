use chrono::NaiveDateTime;
use welds::WeldsModel;

#[derive(Debug, Clone, WeldsModel, sqlx::FromRow)]
#[welds(table = "users")]
pub(crate) struct DBUser {
    #[welds(primary_key)]
    pub id: String,
    pub username: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub created_at: NaiveDateTime,
    pub created_by: String,
}
