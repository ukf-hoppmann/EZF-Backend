/// Imports the `Form` struct or enum from the `FormData` module located in the parent directory.
///
/// This allows usage of `Form` within the current module without needing to specify the full path.
///
/// # Example
/// ```
/// let form = Form::new();
/// ```
use super::FormData::Form;
use crate::Interfaces::{IData::IData, KindOfDataType};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{error, Value};
use std::any::Any;
use Common::Interfaces::IDynamic::IDynamic;

#[repr(C)]
#[derive(Debug, Default, Clone, Hash, Eq, PartialEq, Serialize, Deserialize)]
pub struct ProcessesCore {
    pub piz: String,
    pub patient_id: String,
    pub processes: Option<Vec<Process>>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for ProcessesCore {}
unsafe impl Sync for ProcessesCore {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for ProcessesCore {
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
impl IData for ProcessesCore {
    fn getType(&self) -> KindOfDataType {
        KindOfDataType::ProcessCore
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
    pub process_value_id: Option<String>,
    pub created_at: Value,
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
        KindOfDataType::Process
    }

    fn to_box(&self) -> Box<dyn IData> {
        Box::new(self.clone())
    }

    fn to_json(&self) -> error::Result<String> {
        let result = serde_json::to_string(&self)?;
        Ok(result)
    }
}
