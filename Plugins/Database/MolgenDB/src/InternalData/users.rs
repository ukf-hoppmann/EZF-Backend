/// Represents a date and time without timezone information, typically used for storing and manipulating
/// date-time values in a database or other contexts where timezone is not required.
///
/// This type is provided by the `chrono` crate and supports various operations such as parsing,
/// formatting, and arithmetic on date-time values.
///
/// # Example
///
/// ```rust
/// use chrono::NaiveDateTime;
/// let dt = NaiveDateTime::parse_from_str("2024-06-01 12:34:56", "%Y-%m-%d %H:%M:%S").unwrap();
/// ```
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
