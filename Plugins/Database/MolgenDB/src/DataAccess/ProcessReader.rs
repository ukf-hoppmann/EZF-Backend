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
        connector: &MssqlClient,
    ) -> Result<Vec<DbState<DBProcess>>, WeldsError> {
        let query = DBProcess::all();
        let processes = query.run(connector).await?.into_iter().collect();
        Ok(processes)
    }
}
