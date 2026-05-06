/// Represents persistent data that can be serialized and deserialized.
///
/// # Fields
/// - `data`: An optional boxed trait object implementing `IData`, representing the core data.
/// - `error`: An optional `ErrorData` object, representing any associated error information.
///
/// # Safety
/// This struct is marked as `Send` and `Sync` via unsafe implementations, allowing it to be safely shared and transferred across threads.
///
/// # Trait Implementations
/// - Implements `IDynamic` for dynamic type casting.
/// - Implements `IData` for data type identification, cloning, and JSON serialization.
///
/// # Usage
/// Used as a container for data and error information in a persistent context, supporting dynamic dispatch and serialization.
use crate::Data::Error::ErrorData;
use crate::Interfaces::{ IData::IData, KindOfDataType };
use serde::{ Deserialize, Serialize };
use serde_json::error;
use std::any::Any;
use Common::Interfaces::IDynamic::IDynamic;

#[repr(C)]
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct PersistData {
    pub data: Option<Box<dyn IData>>,
    pub error: Option<ErrorData>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for PersistData {}
unsafe impl Sync for PersistData {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for PersistData {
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
impl IData for PersistData {
    fn get_type(&self) -> KindOfDataType {
        KindOfDataType::PersistData
    }

    fn to_box(&self) -> Box<dyn IData> {
        Box::new(PersistData {
            data: self.data.as_ref().map(|f| f.to_box()),
            error: self.error.clone(),
        })
    }

    fn to_json(&self) -> error::Result<String> {
        let result = serde_json::to_string(self)?;
        Ok(result)
    }
}
