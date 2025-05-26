/// Reads the process table and retrieves all `DBProcess` entries created by the specified user.
///
/// # Arguments
///
/// * `userId` - A reference to the user ID string used to filter the processes by their creator.
/// * `connector` - A reference to the MSSQL client used to execute the database query.
///
/// # Returns
///
/// Returns a `Result` containing a vector of `DbState<DBProcess>` for all processes created by the given user,
/// or a `WeldsError` if the query fails.
///
/// # Errors
///
/// Returns a `WeldsError` if the database query fails.
///
/// # Example
///
/// ```rust
/// let processes = readProcessTable(&user_id, &connector).await?;
/// ```

const _TIMESTAMP_FILE: &'static str = "timestamp.json";

/// Struct that safes information about the last change in onkostar, the path of the timestamp-file and the pizlist

pub(crate) mod ProcessReader {
    use crate::InternalData::process::DBProcess;
    use welds::{connections::mssql::MssqlClient, state::DbState, WeldsError};

    /// Function that get the data for each attribute
    ///
    /// # Return
    ///
    /// * `Self`- as type Patientidentifier
    pub(crate) async fn readProcessTable(
        userId: &String,
        connector: &MssqlClient,
    ) -> Result<Vec<DbState<DBProcess>>, WeldsError> {
        let query = DBProcess::all();
        let processResults: Vec<_> = query.run(connector).await?.into_iter().collect();
        let processes = processResults
            .into_iter()
            .enumerate()
            .filter_map(|s| {
                if s.1.created_by.eq(userId) {
                    Some(s.1)
                } else {
                    None
                }
            })
            .into_iter()
            .collect::<Vec<_>>();
        Ok(processes)
    }
}
