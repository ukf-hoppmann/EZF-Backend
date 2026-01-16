/// This module contains submodules for various database query transformations,
/// including entities, form fields, form lists, patient lists, process lists,
/// table row counts, user groups, and views.
///
/// # Submodules
/// - `Entities`: Handles entity-related queries.
/// - `FormFieldsByFormId`: Retrieves form fields by form ID.
/// - `FormListByProcessId`: Retrieves form lists by process ID.
/// - `Patientlist`: Handles patient list queries.
/// - `ProcessListByPatientId`: Retrieves process lists by patient ID.
/// - `ProcessListTemplate`: Handles process list templates.
/// - `TableRowCount`: Retrieves row counts for tables.
/// - `UserGroups`: Handles user group queries.
/// - `ViewByProcessId`: Retrieves views by process ID.
/// - `ViewProcessValuesByProcessId`: Retrieves process values for views by process ID.
/// - `ViewProcessValuesByProcessIdRowCount`: Retrieves row counts for process values by process ID.
/// - `ViewbyProcessIdRowCount`: Retrieves row counts for views by process ID.
///
/// # Enums
/// - `UriFilterTableKey`: Enum representing keys used for filtering and sorting
///   in URI queries, such as sort columns, filter columns, and row ranges.
pub(crate) mod Entities;
pub(crate) mod FormFieldsByFormId;
pub(crate) mod FormListByProcessId;
pub(crate) mod Patientlist;
pub(crate) mod ProcessListByPatientId;
pub(crate) mod ProcessListTemplate;
pub(crate) mod TableRowCount;
pub(crate) mod UserGroups;
pub(crate) mod ViewByProcessId;
//pub(crate) mod ViewProcessValuesByProcessId;
//pub(crate) mod ViewProcessValuesByProcessIdRowCount;
pub(crate) mod ViewbyProcessIdRowCount;

custom_derive! {
    #[derive(Debug, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum UriFilterTableKey {
        SORTCOLS = 0x1,
        FILTERCOLS = 0x2,
        STARTROW = 0x3,
        ENDROW = 0x4,
    }
}
