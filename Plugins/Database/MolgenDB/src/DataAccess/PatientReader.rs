/// Reads patient data from the database table based on the specified column and elements.
///
/// # Arguments
///
/// * `column` - The name of the column to filter by.
/// * `elements` - The elements or values to filter for in the specified column.
/// * `connector` - A reference to the database client used for executing the query.
///
/// # Returns
///
/// Returns a `Result` containing a vector of `DbState<DBPatient>` on success, or a `WeldsError` on failure.
///
/// # Errors
///
/// Returns an error if the database query fails or if there is an issue retrieving the patient data.
///
/// # Example
///
/// ```rust
/// let patients = readPatientTable("id", "123", &connector).await?;
/// ```
pub(crate) mod PatientReader {
    use crate::{
        Filtering::CachedFilterManager::{ SELECT_TABLE_PART },
        InternalData::patient::DBPatient,
    };
    use dyn_fmt::AsStrFormatExt;
    use welds::{ state::DbState, Client, WeldsError };
    use Common::Database::MsSqlWorker::ReadAllTableDataForUserGroup;
    use Infrastructure::Datasource::VerifiedTables;

    const SELECT_WITH_TABLE_PART: &'static str = "WITH foundItems AS ({})";
    const SELECT_EXTENSION_TABLE_PART: &'static str = "SELECT DISTINCT * FROM foundItems";

    pub(crate) async fn readPatientTable(
        column: &str,
        elements: &str,
        connector: &dyn Client
    ) -> Result<Vec<DbState<DBPatient>>, WeldsError> {
        let sqlTablePart = SELECT_TABLE_PART.format(
            &[&VerifiedTables::PATIENTS.to_string().to_lowercase(), column, elements]
        );

        let sqlExpression = SELECT_WITH_TABLE_PART.format(&[&sqlTablePart]);
        let sqlExtension = SELECT_EXTENSION_TABLE_PART.to_string();

        let patients = ReadAllTableDataForUserGroup::<DBPatient>(
            &format!("{}\n{}", sqlExpression, sqlExtension),
            connector
        ).await?;
        Ok(patients)
    }
}
