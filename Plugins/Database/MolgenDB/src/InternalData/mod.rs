pub(crate) mod Scheme;
pub(crate) mod patient_identifiers;
pub(crate) mod patients;
pub(crate) mod process;

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum KindOfFieldType {
        #[default]
        Unknown = 0x0,
        ENUM = 0x1,
        STR = 0x2,
        INTEGER = 0x3,
        DATETIME = 0x4,
        BOOL = 0x5,
        FLOAT = 0x6,
    }
}
