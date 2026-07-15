/// Internal data model modules used by the database plugin.
///
/// This module groups the schema, patient, process, and user-related
/// internal representations shared across the crate.

/// The schema-related internal data structures and helpers.

/// Patient-related internal data structures and helpers.

/// Process-related internal data structures and helpers.

/// User-related internal data structures and helpers.

/// Describes the supported field value types used by the internal data model.
///
/// The numeric discriminants provide stable identifiers that can be stored,
/// serialized, or exchanged with external systems.

/// An unspecified or unsupported field type.
/// Used as the default fallback value.

/// A field whose value must be selected from a predefined set of options.

/// A UTF-8 string field.

/// A signed integer numeric field.

/// A calendar date field without a time component.

/// A date-and-time field.

/// A boolean field.

/// A floating-point numeric field.

/// A field representing a nested or related form.

/// Describes additional option flags or behaviors that can be applied to fields.
///
/// These values define validation rules, UI behavior, or relationships between
/// field values in the internal data model.

/// No option type is specified.
/// Used as the default fallback value.

/// Indicates that a child form value should be used as a label.

/// Requires the field value to be unique across relevant records.

/// Marks the field as mandatory.

/// Restricts the field to a single child form value.

/// Enables a three-state boolean mode, typically representing
/// `true`, `false`, or an unset/unknown state.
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
    THREE_STATE_BOOLEAN = 0x5,
}

crate::impl_enum_display_from_str!(KindOfOptionType {
    Unknown,
    CHILD_FORMVALUE_LABEL,
    UNIQUE_FIELDVALUE,
    REQUIRED_FIELD,
    SINGLE_CHILD_FORMVALUE,
    THREE_STATE_BOOLEAN,
});
