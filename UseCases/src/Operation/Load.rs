use std::io::{Error, ErrorKind};

use crate::Interfaces::{IDataSource::IDataSource, IOperation::IOperation, IResponse::IResponse};

/*
 * This struct represents the load operation
 */
#[derive(Default)]
pub(crate) struct Load {
    /*
     * This field represents the data source
     */
    pub(crate) dataSource: Option<Box<dyn IDataSource>>,
    // TO DO: Add more option loading
    // can have different data types eg. enum or strings ...
    pub(crate) loadOptions: Option<super::Optionals>,
}

impl IOperation for Load {
    /*
     * This function is used to apply the domain
     */
    fn apply(&mut self) -> anyhow::Result<Box<dyn IResponse>> {
        if self.dataSource.is_some() {
            // let op = self.dataSource.as_ref().unwrap().as_ref();
            // return op.apply();
            return self.dataSource.as_mut().unwrap().apply();
        }

        Err(Error::from(ErrorKind::Other).into())
    }
}

/*
 * This implementation is used to implement the Load struct
 */
impl Load {
    /*
     * This function is used to setup the domain
     */
    pub(crate) fn new(dataSource: Box<dyn IDataSource>) -> Self {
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
