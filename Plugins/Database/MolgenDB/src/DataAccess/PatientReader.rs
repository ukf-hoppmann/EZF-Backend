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
/// ```ignore
/// let patients = read_patient_table("id", "123", &connector).await?;
/// ```
pub(crate) mod PatientReader {
    use crate::{
        Filtering::CachedFilterManager::SELECT_TABLE_PART,
        InternalData::patient::DBPatient,
    };
    use Common::Database::MsSqlWorker::ReadAllTableDataForUserGroup;
    use dyn_fmt::AsStrFormatExt;
    use Infrastructure::Datasource::VerifiedTables;
    use welds::{ state::DbState, Client, WeldsError };

    const SELECT_WITH_TABLE_PART: &str = "WITH foundItems AS ({})";
    const SELECT_EXTENSION_TABLE_PART: &str = "SELECT DISTINCT * FROM foundItems";

    fn build_patient_query(column: &str, elements: &str) -> String {
        let table_name = VerifiedTables::PATIENTS.to_string().to_lowercase();

        let sql_table_part = SELECT_TABLE_PART.format(&[&table_name, column, elements]);
        let sql_expression = SELECT_WITH_TABLE_PART.format(&[&sql_table_part]);

        format!("{sql_expression}\n{SELECT_EXTENSION_TABLE_PART}")
    }

    pub(crate) async fn read_patient_table(
        column: &str,
        elements: &str,
        connector: &dyn Client
    ) -> Result<Vec<DbState<DBPatient>>, WeldsError> {
        let query = build_patient_query(column, elements);

        ReadAllTableDataForUserGroup::<DBPatient>(&query, connector).await
    }
}
