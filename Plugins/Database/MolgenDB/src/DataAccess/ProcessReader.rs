/// Reads all entries from the `DBProcess` table using the provided database connector,
/// filters out processes where the `created_by` field is empty, and returns a vector
/// of `DbState<DBProcess>` representing the valid processes.
///
/// # Arguments
///
/// * `connector` - A reference to a type implementing the `Client` trait, used to interact with the database.
///
/// # Returns
///
/// * `Ok(Vec<DbState<DBProcess>>)` containing all processes with a non-empty `created_by` field.
/// * `Err(WeldsError)` if the database query fails.
///
/// # Errors
///
/// Returns a `WeldsError` if the query execution fails.
///
/// # Example
///
/// ```ignore
/// let processes = read_process_table(&connector).await?;
/// ```

pub(crate) mod ProcessReader {
    use crate::InternalData::process::DBProcess;
    use welds::{ state::DbState, Client, WeldsError };

    pub(crate) async fn read_process_table(
        connector: &dyn Client
    ) -> Result<Vec<DbState<DBProcess>>, WeldsError> {
        let processes = DBProcess::all()
            .run(connector).await?
            .into_iter()
            .filter(|process| !process.created_by.trim().is_empty())
            .collect();

        Ok(processes)
    }
}
