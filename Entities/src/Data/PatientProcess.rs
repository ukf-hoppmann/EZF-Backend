use crate::Interfaces::{IData::IData, KindOfDataType};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::error;
use std::any::Any;
use Common::Interfaces::IDynamic::IDynamic;

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PatientProcesses {
    pub piz: String,
    pub patient_id: String,
    pub processes: Option<Vec<Process>>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for PatientProcesses {}
unsafe impl Sync for PatientProcesses {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for PatientProcesses {
    /*
     * This function returns the plugin as any
     */
    fn as_any(&self) -> &dyn Any {
        self
    }

    /*
     * This function returns the plugin as mutable any
     */
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[typetag::serde]
impl IData for PatientProcesses {
    fn getType(&self) -> KindOfDataType {
        KindOfDataType::PatientProcessData
    }

    fn to_box(&self) -> Box<dyn IData> {
        Box::new(self.clone())
    }

    fn to_json(&self) -> error::Result<String> {
        let result = serde_json::to_string(&self)?;
        Ok(result)
    }
}

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Process {
    pub process_id: String,
    pub process_name: String,
    pub forms: Option<Vec<Form>>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for Process {}
unsafe impl Sync for Process {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for Process {
    /*
     * This function returns the plugin as any
     */
    fn as_any(&self) -> &dyn Any {
        self
    }

    /*
     * This function returns the plugin as mutable any
     */
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[typetag::serde]
impl IData for Process {
    fn getType(&self) -> KindOfDataType {
        KindOfDataType::ProcessData
    }

    fn to_box(&self) -> Box<dyn IData> {
        Box::new(self.clone())
    }

    fn to_json(&self) -> error::Result<String> {
        let result = serde_json::to_string(&self)?;
        Ok(result)
    }
}

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Form {
    pub form_id: String,
    pub form_name: String,
    pub form_position: i32,
    pub form_fields: Option<Vec<Field>>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for Form {}
unsafe impl Sync for Form {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for Form {
    /*
     * This function returns the plugin as any
     */
    fn as_any(&self) -> &dyn Any {
        self
    }

    /*
     * This function returns the plugin as mutable any
     */
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[typetag::serde]
impl IData for Form {
    fn getType(&self) -> KindOfDataType {
        KindOfDataType::FormData
    }

    fn to_box(&self) -> Box<dyn IData> {
        Box::new(self.clone())
    }

    fn to_json(&self) -> error::Result<String> {
        let result = serde_json::to_string(&self)?;
        Ok(result)
    }
}

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Field {
    pub field_id: String,
    pub field_name: String,
    pub field_type: String,
    pub field_value: serde_json::Value,
    pub field_mandatory: bool,
    pub field_order: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enum_values: Option<Vec<String>>, // Only relevant for enum type fields
}
