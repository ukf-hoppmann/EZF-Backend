const _TIMESTAMP_FILE: &'static str = "timestamp.json";

/// Struct that safes information about the last change in onkostar, the path of the timestamp-file and the pizlist

pub(crate) mod PatientReader {
    use welds::{connections::mssql::MssqlClient, state::DbState};

    use crate::InternalData::patients::Patient; //pub identifier: PatientIdentifier,

    /// Function that get the data for each attribute
    ///
    /// # Return
    ///
    /// * `Self`- as type Patientidentifier
    pub(crate) async fn _readPatientsTable(
        connector: &MssqlClient,
    ) -> Result<Vec<DbState<Patient>>, Box<dyn std::error::Error>> {
        let query = Patient::all();
        let patients = query.run(connector).await?.into_iter().collect();
        Ok(patients)
    }
}
