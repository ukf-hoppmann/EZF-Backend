/// Reads the patient table and returns all patients created by the specified user.
///
/// # Arguments
///
/// * `userId` - A reference to a `String` representing the user ID to filter patients by the creator.
/// * `connector` - A reference to an `MssqlClient` used to execute the database query.
///
/// # Returns
///
/// Returns a `Result` containing a `Vec` of `DbState<DBPatient>` for all patients created by the given user,
/// or a `WeldsError` if the query fails.
///
/// # Errors
///
/// Returns a `WeldsError` if the database query fails.
///
/// # Example
///
/// ```rust
/// let patients = readPatientTable(&column, elements, &connector).await?;
/// ```
pub(crate) mod PatientReader {
    use crate::{
        Filtering::CachedFilterManager::{
            PATIENTS_TABLENAME, SELECT_EXTENSION_TABLE_PART, SELECT_TABLE_PART,
            SELECT_WITH_TABLE_PART,
        },
        InternalData::patient::DBPatient,
    };
    use dyn_fmt::AsStrFormatExt;
    use std::collections::HashMap;
    use strfmt::strfmt;
    use welds::{state::DbState, Client, WeldsError};
    use Common::Database::MsSqlWorker::ReadAllTableDataForUserGroup;

    /// Function that get the data for each attribute
    ///
    /// # Return
    ///
    /// * `Self`- as type Patientidentifier
    pub(crate) async fn _readPatientTable(
        column: &str,
        elements: &str,
        connector: &dyn Client,
    ) -> Result<Vec<DbState<DBPatient>>, WeldsError> {
        let sqlTablePart = SELECT_TABLE_PART.format(&[PATIENTS_TABLENAME, column, elements]);
        let mut sqlExpression = SELECT_WITH_TABLE_PART.format(&[&sqlTablePart]);
        let mut sqlExtension = SELECT_EXTENSION_TABLE_PART.to_string();

        let mut vars: HashMap<String, String> = HashMap::new();
        vars.insert("filtered_table_conditions".to_string(), String::default());
        sqlExpression = strfmt(&sqlExpression, &vars).unwrap();

        let mut vars: HashMap<String, String> = HashMap::new();
        vars.insert("where_command".to_string(), String::default());
        vars.insert("filteredwhereclause".to_string(), String::default());
        sqlExtension = strfmt(&sqlExtension, &vars).unwrap();

        let patients = ReadAllTableDataForUserGroup::<DBPatient>(
            &format!("{}\n{}", sqlExpression, sqlExtension),
            connector,
        )
        .await?;
        Ok(patients)
    }
}
