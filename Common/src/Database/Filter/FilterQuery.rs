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
    pub pivotcolumns: Vec<Pivotcolumn>,
    pub sorting: Option<Sorting>,
    pub filtering: Option<Filtering>,
    pub startrow: Option<Startrow>,
    pub endrow: Option<Endrow>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pivotcolumn {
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
    pub sortaction: String,
    pub column: String,
    pub order: String,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Filtering {
    #[serde(rename = "type")]
    pub type_field: String,
    pub description: String,
    pub conjunctions: Option<Vec<String>>,
    pub columns: Vec<Column>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    #[serde(rename = "type")]
    pub type_field: String,
    pub pivot: String,
    pub expression: String,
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
