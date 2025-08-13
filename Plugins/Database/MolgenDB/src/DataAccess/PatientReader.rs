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
/// let patients = readPatientTable(&user_id, &connector).await?;
/// ```
pub(crate) mod PatientReader {
    use crate::InternalData::patient::DBPatient;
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
        let tablename = "patients";
        let patients =
            ReadAllTableDataForUserGroup::<DBPatient>(tablename, column, elements, connector)
                .await?;
        Ok(patients)

        // let query = DBPatient::all();
        // let patientResults: Vec<_> = query.run(connector).await?.into_iter().collect();
        // let processes = patientResults
        //     .into_iter()
        //     .enumerate()
        //     .filter_map(|s| {
        //         if !s.1.created_by.is_empty() {
        //             Some(s.1)
        //         } else {
        //             None
        //         }
        //     })
        //     .into_iter()
        //     .collect::<Vec<_>>();
        // Ok(processes)
    }
}
