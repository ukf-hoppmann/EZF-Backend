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
        this.operationSetup(dataSource);
        this
    }

    /*
     * This function is used to setup the domain
     */
    fn operationSetup(&mut self, dataSource: Box<dyn IDataSource>) {
        // TODO setup internals here ...
        self.dataSource = Some(dataSource);
    }
}
