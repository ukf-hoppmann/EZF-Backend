pub(crate) mod Delete;
pub(crate) mod Filter;
pub(crate) mod Load;
pub(crate) mod Save;

#[derive(Debug, Clone)]
pub enum Optionals {
    StrData(String),
    FloatData(f32),
}

custom_derive! {
    #[derive(Debug, Default, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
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
    #[derive(Debug, Default, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum KindOfDomain {
        #[default]
        Unknown = 0x0,
        SeqManager = 0x1,
        ProcessTracker = 0x2,
        Panel = 0x3,
    }
}

custom_derive! {
    #[derive(Debug, Default, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum KindOfUserFunction {
        #[default]
        Unknown = 0x0,
        Configuration = 0x1,
        SinglePatient = 0x2,
        Patientlist = 0x3,
    }
}
