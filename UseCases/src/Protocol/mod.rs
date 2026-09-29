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
