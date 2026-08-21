/// Validates that all patient IDs in the provided slice are unique.
///
/// # Arguments
///
/// * `patient_ids` - A slice of `Uuid` values representing patient identifiers
///
/// # Returns
///
/// * `Ok(())` if all patient IDs are unique
/// * `Err(WeldsError::MigrationError)` if any duplicate patient ID is found
pub(crate) mod SnvValue;

use std::collections::HashSet;
use uuid::Uuid;
use welds::WeldsError;

fn ensure_unique_patient_ids(patient_ids: &[Uuid]) -> Result<(), WeldsError> {
    let mut seen = HashSet::new();
    for patient_id in patient_ids {
        if !seen.insert(*patient_id) {
            return Err(
                WeldsError::MigrationError(format!("duplicate patient id {:?}", *patient_id))
            );
        }
    }
    Ok(())
}
