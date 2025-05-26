/// Represents a date and time without timezone information.
///
/// `NaiveDateTime` is part of the `chrono` crate and is used for handling
/// date and time values that are not associated with any specific timezone.
/// It combines a `NaiveDate` and a `NaiveTime` into a single structure,
/// allowing for operations and formatting of local date-time values.
///
/// # Examples
///
/// ```
/// use chrono::NaiveDateTime;
///
/// let dt = NaiveDateTime::parse_from_str("2024-06-01 12:34:56", "%Y-%m-%d %H:%M:%S").unwrap();
/// println!("{}", dt); // Output: 2024-06-01 12:34:56
/// ```
///
/// # See also
///
/// - [`chrono::DateTime`] for timezone-aware date and time.
/// - [`chrono::NaiveDate`] and [`chrono::NaiveTime`] for separate date and time handling.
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
