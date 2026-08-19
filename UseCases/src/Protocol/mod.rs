/// The `GeneralFuncton` enum defines general protocol functions for configuration,
/// patient, and user data management. Each variant is associated with a unique
/// hexadecimal value for protocol identification.
///
/// Variants:
/// - `GetMainConfig`: Retrieves the main configuration (default).
/// - `GetPatientListFromFiles`: Reads the patient list from files.
/// - `GetPatientListFromDatabase`: Reads the patient list from the database.
/// - `SetPatientToFile`: Writes patient data to a file.
/// - `SetPatientToDatabase`: Writes patient data to the database.
/// - `SetUserToFile`: Writes user data to a file.
/// - `SetUserToDatabase`: Writes user data to the database.

/// The `ProcessTrackerFuncton` enum defines protocol functions related to process
/// tracking, including reading and writing process and form data in the database.
/// Each variant is associated with a unique hexadecimal value for protocol identification.
///
/// Variants:
/// - `GetTemplateProcessList`: Retrieves the list of template processes (default).
/// - `GetFormListByProcessId`: Retrieves the list of forms by process ID.
/// - `GetFormFieldsByFormId`: Retrieves the form fields by form ID.
/// - `GetProcessListByPatientId`: Retrieves the process list by patient ID.
/// - `PersistProcessForm`: Persists a process form to the database.
/// - `ProcessTemplateLoader`: Loads process templates into the database.
pub mod Builder;

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum GeneralFuncton {
        #[default]
        GetMainConfig = 0x1,
        // reading data
        GetPatientListFromFiles = 0x10,
        GetPatientListFromDatabase = 0x11,
        GetTableRowCountFromFiles = 0x12,
        GetTableRowCountFromDatabase = 0x13,
        // writing data
        SetPatientToFile = 0x20,
        SetPatientToDatabase = 0x21,
        SetUserToFile = 0x22,
        SetUserToDatabase = 0x23,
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
        GetRecursiveFormFieldsByFormId = 0x4,
        GetFieldExtension = 0x5,
        GetProcessListByPatientId = 0x6,
        GetViewByProcessIdRowCount = 0x7,
        GetViewByProcessId = 0x8,
        DatasetExporter = 0x9,
        // writing to database
        PersistProcessForm = 0x100,
        PersistRecursiveProcessForm = 0x110,
        ProcessTemplateImporter = 0x120,
        DatasetImporter = 0x130,
        // for analysis database and error debugging
        PersistAllPatientsForAnalysis = 0x200,
    }
}

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum VariantFilterFuncton {
        #[default]
        LoadSnvData = 0x1,
        GetSnvCache = 0x2,
    }
}
