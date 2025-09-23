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

pub(crate) const IN_SELECT_PART: &'static str = "SELECT {} FROM {}";
pub(crate) const SELECT_TABLE_PART: &'static str = "SELECT DISTINCT * FROM {} WHERE {} IN ({})";

custom_derive! {
    #[derive(Debug, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum UriFilterTableKey {
        SORTCOLS = 0x1,
        FILTERCOLS = 0x2,
        STARTROW = 0x3,
        ENDROW = 0x4,
    }
}
