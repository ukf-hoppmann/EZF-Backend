/// Reads patient data from the database table for the specified column and elements.
///
/// This asynchronous function constructs and executes a SQL query to retrieve patient records
/// from the database, using the provided column and elements as part of the query. It utilizes
/// predefined SQL template parts and formats them with the necessary parameters. The function
/// returns a vector of `DbState<DBPatient>` representing the patient records.
///
/// # Arguments
///
/// * `column` - The name of the column to select from the patient table.
/// * `elements` - The elements or conditions to include in the selection.
/// * `connector` - A reference to the database client used to execute the query.
///
/// # Returns
///
/// * `Result<Vec<DbState<DBPatient>>, WeldsError>` - On success, returns a vector of patient records;
///   on failure, returns a `WeldsError`.
///
/// # Errors
///
/// Returns a `WeldsError` if the database query fails or if there is an error formatting the SQL.
///
/// # Example
///
/// ```rust,ignore
/// let patients = _readPatientTable("id", "1,2,3", &db_client).await?;
/// ```
pub(crate) mod PatientReader {
    use crate::{
        Filtering::CachedFilterManager::{
            SELECT_EXTENSION_TABLE_PART, SELECT_TABLE_PART, SELECT_WITH_TABLE_PART,
        },
        InternalData::patient::DBPatient,
    };
    use dyn_fmt::AsStrFormatExt;
    use std::collections::HashMap;
    use strfmt::strfmt;
    use welds::{state::DbState, Client, WeldsError};
    use Common::Database::MsSqlWorker::ReadAllTableDataForUserGroup;
    use Infrastructure::Datasource::VerifiedTables;

    /// Function that get the data for each attribute
    ///
    /// # Return
    ///
    /// * `Self`- as type Patientidentifier
    pub(crate) async fn _readPatientTable(
        column: &str,
        elements: &str,
        connector: &dyn Client,
    ) -> Result<Vec<DbState<DBPatient>>, WeldsError> {
        let sqlTablePart = SELECT_TABLE_PART.format(&[
            &VerifiedTables::PATIENTS.to_string().to_lowercase(),
            column,
            elements,
        ]);
        let mut sqlExpression = SELECT_WITH_TABLE_PART.format(&[&sqlTablePart]);
        let mut sqlExtension = SELECT_EXTENSION_TABLE_PART.to_string();

        let mut vars: HashMap<String, String> = HashMap::new();
        vars.insert("filtered_table_conditions".to_string(), String::default());
        sqlExpression = strfmt(&sqlExpression, &vars).unwrap_or_default();

        let mut vars: HashMap<String, String> = HashMap::new();
        vars.insert("where_command".to_string(), String::default());
        vars.insert("filteredwhereclause".to_string(), String::default());
        sqlExtension = strfmt(&sqlExtension, &vars).unwrap_or_default();

        let patients = ReadAllTableDataForUserGroup::<DBPatient>(
            &format!("{}\n{}", sqlExpression, sqlExtension),
            connector,
        )
        .await?;
        Ok(patients)
    }
}
