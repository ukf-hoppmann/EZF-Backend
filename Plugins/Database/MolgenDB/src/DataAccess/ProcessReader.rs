const _TIMESTAMP_FILE: &'static str = "timestamp.json";

/// Struct that safes information about the last change in onkostar, the path of the timestamp-file and the pizlist

pub(crate) mod PatientReader {
    use welds::{connections::mssql::MssqlClient, state::DbState, WeldsError};

    use crate::InternalData::process::DBProcess;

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
