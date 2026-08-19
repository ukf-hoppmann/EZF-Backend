/// Defines internal data structures and enumerations for the MolgenDB plugin.
///
/// This module exposes submodules for managing database schemes, patients, processes, and users.
/// It also defines two key enumerations used throughout the database layer:
///
/// - `KindOfFieldType`: Represents the various data types that can be stored in database fields.
/// - `KindOfOptionType`: Represents configuration options for field behavior and constraints.
///
/// Both enumerations implement `Display` and `FromStr` traits via the `impl_enum_display_from_str!` macro,
/// allowing for convenient string conversions.
pub(crate) mod Scheme;
pub(crate) mod patient;
pub(crate) mod process;
pub(crate) mod users;

#[derive(Debug, Default, Copy, Clone, Hash, Eq, PartialEq)]
pub enum KindOfFieldType {
    #[default]
    Unknown = 0x0,
    ENUM = 0x1,
    STR = 0x2,
    INTEGER = 0x3,
    DATE = 0x4,
    DATETIME = 0x5,
    BOOL = 0x6,
    FLOAT = 0x7,
    FORM = 0x8,
}

crate::impl_enum_display_from_str!(KindOfFieldType {
    Unknown,
    ENUM,
    STR,
    INTEGER,
    DATE,
    DATETIME,
    BOOL,
    FLOAT,
    FORM,
});

#[allow(non_camel_case_types)]
#[derive(Debug, Default, Copy, Clone, Hash, Eq, PartialEq)]
pub enum KindOfOptionType {
    #[default]
    Unknown = 0x0,
    CHILD_FORMVALUE_LABEL = 0x1,
    UNIQUE_FIELDVALUE = 0x2,
}

crate::impl_enum_display_from_str!(KindOfOptionType {
    Unknown,
    CHILD_FORMVALUE_LABEL,
    UNIQUE_FIELDVALUE,
});
