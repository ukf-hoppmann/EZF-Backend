pub mod Database;
pub mod File;

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum QueryType {
        #[default]
        Unknown = 0x0,
        QueryPatientlist = 0x1,
        // -----------------------
        QueryPatientlistForm = 0x100,
    }
}

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum KindOfDatabase {
        OnkoStar = 0x1,
        #[default]
        MolgenDB = 0x2,
    }
}
