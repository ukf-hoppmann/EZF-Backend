use serde::{ Deserialize, Serialize };

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct SimplePatientRow {
    #[serde(rename = "Id")]
    pub patient_id: String,
    #[serde(rename = "createdBy")]
    pub created_by: String,
    #[serde(rename = "primary_hospital_id")]
    pub primary_hospital_id: String,
    #[serde(rename = "first_name")]
    pub first_name: String,
    #[serde(rename = "last_name")]
    pub last_name: String,
    #[serde(rename = "date_of_birth")]
    pub date_of_birth: String,
    #[serde(rename = "sex")]
    pub sex: String,
}
