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
        Filtering::CachedFilterManager::PATIENTS_TABLENAME, InternalData::patient::DBPatient,
        Transformation::Query::SELECT_TABLE_PART,
    };
    use dyn_fmt::AsStrFormatExt;
    use welds::{state::DbState, Client, WeldsError};
    use Common::Database::MsSqlWorker::ReadAllTableDataForUserGroup;

    /// Function that get the data for each attribute
    ///
    /// # Return
    ///
    /// * `Self`- as type Patientidentifier
    pub(crate) async fn readPatientTable(
        column: &str,
        elements: &str,
        connector: &dyn Client,
    ) -> Result<Vec<DbState<DBPatient>>, WeldsError> {
        let expression = SELECT_TABLE_PART.format(&[PATIENTS_TABLENAME, column, elements]);
        let patients = ReadAllTableDataForUserGroup::<DBPatient>(&expression, connector).await?;
        Ok(patients)
    }
}
