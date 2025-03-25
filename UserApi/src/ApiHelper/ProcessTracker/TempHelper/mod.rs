// use schemars::JsonSchema;
// use serde::{Deserialize, Serialize};

// #[derive(Debug, Serialize, Deserialize, JsonSchema)]
// pub struct Patient {
//     pub piz: String,
//     pub processes: Option<Vec<Process>>,
// }

// impl Patient {
//     pub fn new() -> Self {
//         Self {
//             piz: "".to_string(),
//             processes: None,
//         }
//     }
    
// }


// #[derive(Debug, Serialize, Deserialize, JsonSchema)]
// pub struct Process {
//     pub process_id: String,
//     pub process_name: String,
//     pub forms: Option<Vec<Form>>,
// }

// impl Process {
//     pub fn new() -> Self {
//         Self {
//             process_id: "".to_string(),
//             process_name: "".to_string(),
//             forms: None,
//         }
//     }
    
// }


// #[derive(Debug, Serialize, Deserialize, JsonSchema)]
// pub struct Form {
//     pub form_id: String,
//     pub form_name: String,
//     pub form_position: u32,
//     pub form_fields: Option<Vec<Field>>,
// }

// impl Form {
//     pub fn new() -> Self {
//         Self {
//             form_id: "".to_string(),
//             form_name: "".to_string(),
//             form_position: 0,
//             form_fields: None,
//         }
//     }
    
// }



// #[derive(Debug, Serialize, Deserialize, JsonSchema)]
// pub struct Field {
//     pub field_id: String,
//     pub field_name: String,
//     pub field_type: String,
//     pub field_value: serde_json::Value,
//     pub field_mandatory: bool,
//     pub field_order: u32,
//     #[serde(skip_serializing_if = "Option::is_none")]
//     pub enum_values: Option<Vec<String>>, // Only relevant for enum type fields
// }


