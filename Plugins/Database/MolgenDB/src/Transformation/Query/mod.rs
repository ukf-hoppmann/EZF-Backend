/// This module contains submodules for various database query transformations,
/// including entities, form fields, patient and process lists, table row counts,
/// user groups, and views. Each submodule encapsulates logic for a specific
/// query or transformation related to the MolgenDB plugin.
///
/// The `UriFilterTableKey` enum defines keys used for filtering and sorting
/// table data via URI parameters. The keys include:
/// - `SORTCOLS`: Specifies columns to sort by.
/// - `FILTERCOLS`: Specifies columns to filter by.
/// - `STARTROW`: Specifies the starting row for pagination.
/// - `ENDROW`: Specifies the ending row for pagination.
///
/// Some modules are commented out and may be under development or deprecated.
pub(crate) mod Entities;
pub(crate) mod FormFieldsByFormId;
pub(crate) mod FormListByProcessId;
pub(crate) mod Patientlist;
pub(crate) mod ProcessListByPatientId;
pub(crate) mod ProcessListTemplate;
pub(crate) mod TableRowCount;
pub(crate) mod UserGroups;
pub(crate) mod ViewByProcessId;
pub(crate) mod ViewbyProcessIdRowCount;
//pub(crate) mod ViewProcessValuesByProcessId;
//pub(crate) mod ViewProcessValuesByProcessIdRowCount;

custom_derive! {
    #[derive(Debug, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum UriFilterTableKey {
        SORTCOLS = 0x1,
        FILTERCOLS = 0x2,
        STARTROW = 0x3,
        ENDROW = 0x4,
    }
}
