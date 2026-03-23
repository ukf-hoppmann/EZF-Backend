/// This module contains submodules related to database queries and transformations.
///
/// # Submodules
/// - `DBExport`: Handles database export functionality.
/// - `Entities`: Defines database entities.
/// - `FormFieldsByFormId`: Retrieves form fields by form ID.
/// - `FormListByProcessId`: Retrieves form list by process ID.
/// - `Patientlist`: Manages patient lists.
/// - `ProcessListByPatientId`: Retrieves process list by patient ID.
/// - `ProcessListTemplate`: Provides templates for process lists.
/// - `RecursiveFormFieldsByFormId`: Recursively retrieves form fields by form ID.
/// - `TableRowCount`: Counts rows in database tables.
/// - `UserGroups`: Manages user groups.
/// - `ViewProcessValuesByProcessId`: Views process values by process ID.
/// - `ViewProcessValuesByProcessIdRowCount`: Counts rows of process values by process ID.
///
/// # Enums
/// `UriFilterTableKey` is an enumeration representing keys used for filtering and sorting URI table data.
/// - `SORTCOLS`: Key for sorting columns.
/// - `FILTERCOLS`: Key for filtering columns.
/// - `STARTROW`: Key for specifying the start row.
/// - `ENDROW`: Key for specifying the end row.
pub(crate) mod DBExport;
pub(crate) mod Entities;
pub(crate) mod FormFieldsByFormId;
pub(crate) mod FormListByProcessId;
pub(crate) mod Patientlist;
pub(crate) mod ProcessListByPatientId;
pub(crate) mod ProcessListTemplate;
pub(crate) mod RecursiveFormFieldsByFormId;
pub(crate) mod TableRowCount;
pub(crate) mod UserGroups;
pub(crate) mod ViewProcessValuesByProcessId;
pub(crate) mod ViewProcessValuesByProcessIdRowCount;

custom_derive! {
    #[derive(Debug, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum UriFilterTableKey {
        SORTCOLS = 0x1,
        FILTERCOLS = 0x2,
        STARTROW = 0x3,
        ENDROW = 0x4,
    }
}

pub(crate) fn GetFormIdFromOptions(options: &str) -> Option<String> {
    options.split_once(";").map(|(s, _)| s.to_string())
}

pub(crate) fn _GetChildFormValueIdFromOptions(options: &str) -> Option<String> {
    options.split_once(";").map(|(_, s)| s.to_string())
}
