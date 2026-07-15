/// Represents the different types of fields that can be used within the internal data structures.
///
/// # Variants
/// - `Unknown`: Default value, type is not specified.
/// - `ENUM`: Field is an enumerated type.
/// - `STR`: Field is a string.
/// - `INTEGER`: Field is an integer.
/// - `DATE`: Field is a date.
/// - `DATETIME`: Field is a date and time.
/// - `BOOL`: Field is a boolean (legacy).
/// - `FLOAT`: Field is a floating-point number.
/// - `BOOLEAN`: Field is a boolean (alternative representation).
///
/// The `KindOfFieldType` enum is used to distinguish between different data types for fields.
/// Note that both `BOOL` and `BOOLEAN` represent boolean types, but have different discriminant values.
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
    REQUIRED_FIELD = 0x3,
    SINGLE_CHILD_FORMVALUE = 0x4,
}

crate::impl_enum_display_from_str!(KindOfOptionType {
    Unknown,
    CHILD_FORMVALUE_LABEL,
    UNIQUE_FIELDVALUE,
    REQUIRED_FIELD,
    SINGLE_CHILD_FORMVALUE,
});
