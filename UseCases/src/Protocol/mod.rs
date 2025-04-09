pub mod Builder;

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum GeneralFuncton {
        #[default]
        GetMainConfig = 0x1,
        // reading from database
        GetPatientListFromFiles = 0x2,
        GetPatientListFromDatabase = 0x3,
    }
}

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum ProcessTrackerFuncton {
        #[default]
        // reading from database
        GetTemplateProcessList = 0x1,
        GetFormListByProcessId = 0x2,
        GetFormFieldsByFormId = 0x3,
        GetProcessListByPatientId = 0x4,
        // writing to database
        PersistProcessForm = 0x100,
    }
}
