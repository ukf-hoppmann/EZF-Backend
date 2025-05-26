//! This module defines the core operations and domain kinds for the application.
//!
//! # Submodules
//! - `Delete`: Contains logic for delete operations.
//! - `Filter`: Contains logic for filter operations.
//! - `Load`: Contains logic for load operations.
//! - `Save`: Contains logic for save operations.
//!
//! # Enums
//! - `Optionals`: Represents optional data that can be either a `String` or a `f32` float.
//! - `KindOfOperation`: Enumerates the types of operations that can be performed, such as `Load`, `Save`, `Delete`, and `Filter`.
//! - `KindOfDomain`: Enumerates the different domains in which operations can occur, such as `SeqManager`, `ProcessTracker`, and `Panel`.
pub mod Delete;
pub mod Filter;
pub mod Load;
pub mod Save;

#[derive(Debug, Clone)]
pub enum Optionals {
    StrData(String),
    FloatData(f32),
}

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum KindOfOperation {
        #[default]
        Unknown = 0x0,
        Load = 0x1,
        Save = 0x2,
        Delete = 0x3,
        Filter = 0x4,
    }
}

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum KindOfDomain {
        #[default]
        Unknown = 0x0,
        SeqManager = 0x1,
        ProcessTracker = 0x2,
        Panel = 0x3,
    }
}
