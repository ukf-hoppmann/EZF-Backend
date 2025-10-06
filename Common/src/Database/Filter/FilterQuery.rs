/// Root structure representing the filter query for a table.
///
/// # Fields
/// - `tablefilterquery`: The main filter query parameters for the table.
use serde_derive::Deserialize;
use serde_derive::Serialize;
use serde_json::Value;

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterRoot {
    pub tablefilterquery: Tablefilterquery,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tablefilterquery {
    #[serde(rename = "type")]
    pub type_field: String,
    pub properties: Properties,
    pub required: Vec<Value>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Properties {
    pub columns: Vec<Column>,
    pub sorting: Sorting,
    pub filtering: Filtering,
    pub startrow: Startrow,
    pub endrow: Endrow,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    pub description: String,
    pub table: String,
    #[serde(rename = "type")]
    pub type_field: String,
    pub value: String,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sorting {
    #[serde(rename = "type")]
    pub type_field: String,
    pub description: String,
    pub column: String,
    pub order: String,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Filtering {
    #[serde(rename = "type")]
    pub type_field: String,
    pub description: String,
    pub conjunction: Vec<String>,
    #[serde(rename = "<column1>")]
    pub column1: Column1,
    #[serde(rename = "<column2>")]
    pub column2: Column2,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Column1 {
    #[serde(rename = "type")]
    pub type_field: String,
    pub description: String,
    pub expressions: Vec<String>,
    pub conjunction: String,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Column2 {
    #[serde(rename = "type")]
    pub type_field: String,
    pub description: String,
    pub expressions: Vec<String>,
    pub conjunction: String,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Startrow {
    #[serde(rename = "type")]
    pub type_field: String,
    pub description: String,
    pub minimum: i64,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Endrow {
    #[serde(rename = "type")]
    pub type_field: String,
    pub description: String,
    pub maximum: i64,
}
