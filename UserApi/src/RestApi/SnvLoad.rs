//! REST request contract for loading SNVs for one or more patients.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SnvLoadRequest {
    #[schemars(with = "Vec<String>")]
    pub patient_ids: Vec<Uuid>,
}

impl SnvLoadRequest {
    pub fn validate(&self) -> Result<Vec<Uuid>, String> {
        if self.patient_ids.is_empty() {
            return Err("at least one patient ID is required".into());
        }
        let unique: HashSet<_> = self.patient_ids.iter().collect();
        if unique.len() != self.patient_ids.len() {
            return Err("duplicate patient IDs are not allowed".into());
        }
        Ok(self.patient_ids.clone())
    }
}
