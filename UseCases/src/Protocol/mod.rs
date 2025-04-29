pub mod Builder;

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum GeneralFuncton {
        #[default]
        GetMainConfig = 0x1,
        // reading data
        GetPatientListFromFiles = 0x2,
        GetPatientListFromDatabase = 0x3,
        // writing data
        SetPatientToFile = 0x4,
        SetPatientToDatabase = 0x5,
        SetUserToFile = 0x6,
        SetUserToDatabase = 0x7,
    }
}

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum ProcessTrackerFuncton {
        #[default]
        // reading data from database
        GetTemplateProcessList = 0x1,
        GetFormListByProcessId = 0x2,
        GetFormFieldsByFormId = 0x3,
        GetProcessListByPatientId = 0x4,
        // writing to database
        PersistProcessForm = 0x100,
        ProcessTemplateLoader = 0x110,
    }
}
