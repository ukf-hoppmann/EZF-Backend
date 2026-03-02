/// Imports the necessary interfaces for the Save operation:
/// - `IDataSource`: Trait for data source abstraction.
/// - `IOperation`: Trait representing an operation.
/// - `IResponse`: Trait for operation responses.
use crate::Interfaces::{IDataSource::IDataSource, IOperation::IOperation, IResponse::IResponse};
use std::io::{Error, ErrorKind};

/*
 * This struct represents the load operation
 */
#[derive(Default)]
pub struct Save {
    /*
     * This field represents the data source
     */
    pub(crate) dataSource: Option<Box<dyn IDataSource>>,
    // TO DO: Add more option loading
    // can have different data types eg. enum or strings ...
    pub(crate) loadOptions: Option<super::Optionals>,
}

impl Clone for Save {
    fn clone(&self) -> Self {
        let mut clonedDataSource = None;
        if self.dataSource.is_some() {
            clonedDataSource = Some(self.dataSource.as_ref().unwrap().to_src_box());
        }
        Self {
            loadOptions: self.loadOptions.clone(),
            dataSource: clonedDataSource,
        }
    }
}

impl IOperation for Save {
    /*
     * This function is used to apply the domain
     */
    fn apply(&mut self, user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        if self.dataSource.is_some() {
            return self.dataSource.as_mut().unwrap().apply(user);
        }

        Err(Error::from(ErrorKind::Other).into())
    }

    /*
        This function get the data source interface
    */
    fn getDatasource(&self) -> Option<Box<dyn IDataSource>> {
        if let Some(source) = self.dataSource.as_ref() {
            return Some(source.to_src_box());
        }

        None
    }

    fn to_op_box(&self) -> Box<dyn IOperation> {
        let this = self.clone();
        Box::new(this)
    }
}

/*
 * This implementation is used to implement the Load struct
 */
impl Save {
    /*
     * This function is used to setup the domain
     */
    pub fn new(dataSource: Box<dyn IDataSource>) -> Self {
        let mut this = Self::default();
        this.dataSource = Some(dataSource);
        this.operationSetup();
        this
    }

    /*
     * This function is used to setup the domain
     */
    fn operationSetup(&mut self) {
        self.loadOptions = self
            .dataSource
            .as_ref()
            .unwrap()
            .getRequest()
            .getOptionals();
    }
}
