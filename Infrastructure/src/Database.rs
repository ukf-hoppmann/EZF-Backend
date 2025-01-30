use UseCases::Interfaces::IDataSource::IDataSource;

/*
 * This file represents the database module
 * This module is used to define the database domain
 */
#[derive(Default)]
pub(crate) struct Database {}

impl IDataSource for Database {
    /*
     * This function is used to apply the domain
     */
    fn apply(&mut self) -> bool {
        true
    }
}

/*
 * This implementation is used to implement the Load struct
 */
impl Database {
    /*
     * This function is used to setup the domain
     */
    pub(crate) fn new() -> Self {
        Self::default()
    }
}
