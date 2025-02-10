pub mod IData;
pub mod IDataRepository;

custom_derive! {
    #[derive(Debug, Default, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum KindOfDataType {
        #[default]
        Unknown = 0x0,
        PatientData = 0x1,
        GeneticData = 0x2,
        UserData = 0x3,
        SampleData = 0x4,
        CoreData = 0x5,
        CoreConfig = 0x6,
        Error = 0x7,
    }
}

custom_derive! {
    #[derive(Debug, Default, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum KindOfRepoType {
        #[default]
        Unknown = 0x0,
        CoreDataRepo = 0x1,
        ConfigRepo = 0x2,
        PanelRepo = 0x3,
        ErrorRepo = 0x4,
        TestRepo = 0x100,
    }
}
