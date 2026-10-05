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
use serde::{ Deserialize, Serialize };
use crate::Data::PatientCore::PatientCore;

#[repr(C)]
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct PersistData {
    pub data: Option<PatientCore>,
    pub error: Option<ErrorData>,
}
