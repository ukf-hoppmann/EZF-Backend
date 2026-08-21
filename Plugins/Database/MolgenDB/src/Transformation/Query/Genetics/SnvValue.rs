/// Retrieves SNV (Single Nucleotide Variant) payload data for specified patients from the database.
///
/// This asynchronous function executes a SQL query to fetch SNV payload information for a list of patients.
/// It performs validation on patient IDs, serializes them for the database query, and extracts the payload
/// from the first returned row.
///
/// # Arguments
///
/// * `sql_expression` - A SQL query string used to fetch SNV data
/// * `patient_ids` - A slice of UUIDs representing the patients to retrieve data for
/// * `connector` - A reference to a database client implementing the `Client` trait
///
/// # Returns
///
/// Returns `Ok(String)` containing the SNV payload if successfully retrieved, or `Err(WeldsError)` if:
/// - Patient IDs validation fails
/// - Serialization of patient IDs fails
/// - Database query execution fails
/// - No payload data is found in the query results
///
/// # Errors
///
/// - `WeldsError::MigrationError` - If patient ID validation or serialization fails
/// - `WeldsError::InsertFailed` - If no payload data is detected in the query results
/// - Other `WeldsError` variants from database operations
///
/// # Example
///
/// ```ignore
/// let patient_ids = vec![uuid::Uuid::new_v4()];
/// let result = read_snv_payload("SELECT ...", &patient_ids, &connector).await?;
/// ```
use Common::Database::MsSqlWorker::fetchDataAsync;
use uuid::Uuid;
use welds::{ Client, WeldsError };
use crate::InternalData::Scheme::GeneticModels::SnvLoadJsonRowResultData;

pub(crate) async fn read_snv_payload(
    sql_expression: &str,
    patient_ids: &[Uuid],
    connector: &dyn Client
) -> Result<String, WeldsError> {
    super
        ::ensure_unique_patient_ids(patient_ids)
        .map_err(|error| WeldsError::MigrationError(error.to_string()))?;
    let encoded = serde_json
        ::to_string(patient_ids)
        .map_err(|error| WeldsError::MigrationError(error.to_string()))?;

    let rows = fetchDataAsync::<SnvLoadJsonRowResultData>(
        sql_expression,
        &[&encoded],
        connector
    ).await?;

    let payload = rows
        .first()
        .map(|row| row.payload.clone())
        .ok_or(WeldsError::InsertFailed("Paylaod not detected".into()))?;

    Ok(payload)
}
