use Common::Database::MsSql::SequentiallyData;
use serde::{ Deserialize, Serialize };
use welds::connections::row::MssqlRowWrapper;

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

impl SequentiallyData<MssqlRowWrapper> for SimplePatientRow {
    type Error = welds::connections::Error;

    fn try_from(row: &MssqlRowWrapper) -> Result<Self, Self::Error> {
        let mut this = SimplePatientRow::default();
        let mut iter = row.cells().into_iter();
        while let Some(cell) = iter.next() {
            let name = cell.column().name();
            match name {
                "Id" => {
                    this.patient_id = row.try_get(name)?;
                }
                "createdBy" => {
                    this.created_by = row.try_get(name)?;
                }
                "primary_hospital_id" => {
                    this.primary_hospital_id = row.try_get(name)?;
                }
                "first_name" => {
                    this.first_name = row.try_get(name)?;
                }
                "last_name" => {
                    this.last_name = row.try_get(name)?;
                }
                "date_of_birth" => {
                    this.date_of_birth = row.try_get(name)?;
                }
                "sex" => {
                    this.sex = row.try_get(name)?;
                }
                _ => {
                    // Ignore any other columns
                }
            }
        }
        Ok(this)
    }
}
