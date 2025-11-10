/// Reads all entries from the `DBProcess` table and filters out those where the `created_by` field is empty.
///
/// # Arguments
///
/// * `connector` - A reference to a type implementing the `Client` trait, used to execute the database query.
///
/// # Returns
///
/// Returns a `Result` containing a `Vec` of `DbState<DBProcess>` for all processes where `created_by` is not empty,
/// or a `WeldsError` if the query fails.
///
/// # Errors
///
/// Returns a `WeldsError` if the database query fails.
///
/// # Example
///
/// ```rust
/// let processes = readProcessTable(&connector).await?;
/// ```
const _TIMESTAMP_FILE: &'static str = "timestamp.json";

/// Struct that safes information about the last change in onkostar, the path of the timestamp-file and the pizlist

pub(crate) mod ProcessReader {
    use crate::InternalData::process::DBProcess;
    use welds::{state::DbState, Client, WeldsError};

    /// Function that get the data for each attribute
    ///
    /// # Return
    ///
    /// * `Self`- as type Patientidentifier
    pub(crate) async fn readProcessTable(
        connector: &dyn Client,
    ) -> Result<Vec<DbState<DBProcess>>, WeldsError> {
        let query = DBProcess::all();
        let processResults: Vec<_> = query.run(connector).await?.into_iter().collect();
        let processes = processResults
            .into_iter()
            .enumerate()
            .filter_map(|s| {
                if !s.1.created_by.is_empty() {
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
