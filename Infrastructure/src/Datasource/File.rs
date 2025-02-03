use std::io::{Error, ErrorKind};

use UseCases::{
    Interfaces::{IDataSource::IDataSource, IRequest::IRequest, IResponse::IResponse},
    Operation::KindOfOperation,
};

use crate::Responses::FileResponse::FileResponse;

/*
 * This file represents the database module
 * This module is used to define the database domain
 */
#[derive(Default)]
pub(crate) struct File {
    pub(crate) request: Option<Box<dyn IRequest>>,
}

impl IDataSource for File {
    /*
     * This function is used to apply the domain
     */
    fn apply(&mut self) -> anyhow::Result<Box<dyn IResponse>> {
        let response = FileResponse::default();

        let request = self.getRquest();
        let op = request.getOperation();
        match op {
            KindOfOperation::Load => {
                println!("Ok - now data imported from file!")
            }
            KindOfOperation::Save => {
                println!("Ok - now data exported to file!")
            }
            KindOfOperation::Delete => {
                println!("Ok - now data deleted from file!")
            }
            KindOfOperation::Filter => {
                println!("Ok - now file data filtered!")
            }
            KindOfOperation::Unknown => {
                return Err(Error::from(ErrorKind::Unsupported).into());
            }
        }

        Ok(Box::new(response))
    }

    /*
     * This function is used to get the request
     */
    fn getRquest(&self) -> &dyn IRequest {
        let request = self.request.as_ref().unwrap();
        request.as_ref()
    }
}

/*
 * This implementation is used to implement the Load struct
 */
impl File {
    /*
     * This function is used to setup the domain
     */
    pub(crate) fn new(request: Box<dyn IRequest>) -> Self {
        let mut this = Self::default();
        this.request = Some(request);
        this
    }
}
