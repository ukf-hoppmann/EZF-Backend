/// Represents persisted application data together with an optional error state.
///
/// `PersistData` is a serializable container used to transport or store a dynamically
/// typed `IData` value alongside an `ErrorData` instance when persistence operations
/// succeed partially or fail.
///
/// The `data` field contains the persisted payload when available, while `error`
/// provides contextual error information for the operation.
///
/// This type supports dynamic downcasting through `IDynamic` and runtime-polymorphic
/// serialization through `typetag::serde`.
use crate::Data::Error::ErrorData;
use crate::Interfaces::{ IData::IData, KindOfDataType };
use Common::Interfaces::IDynamic::IDynamic;
use serde::{ Deserialize, Serialize };
use serde_json::error;
use std::any::Any;

#[repr(C)]
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct PersistData {
    pub data: Option<Box<dyn IData>>,
    pub error: Option<ErrorData>,
}

impl IDynamic for PersistData {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[typetag::serde]
impl IData for PersistData {
    fn get_type(&self) -> KindOfDataType {
        KindOfDataType::PersistData
    }

    fn to_box(&self) -> Box<dyn IData> {
        Box::new(Self {
            data: self.data.as_ref().map(|data| data.to_box()),
            error: self.error.clone(),
        })
    }

    fn to_json(&self) -> error::Result<String> {
        serde_json::to_string(self)
    }
}
