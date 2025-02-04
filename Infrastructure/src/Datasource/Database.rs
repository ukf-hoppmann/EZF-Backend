use UseCases::{
    Interfaces::{IDataSource::IDataSource, IRequest::IRequest, IResponse::IResponse},
    Operation::KindOfOperation,
};

use crate::Responses::LoadDatabaseResponse::LoadDatabaseResponse;

/*
 * This file represents the database module
 * This module is used to define the database domain
 */
#[derive(Default)]
pub(crate) struct Database {
    pub(crate) request: Option<Box<dyn IRequest>>,
}

impl IDataSource for Database {
    /*
        This function applies the domain of the plugin
    */
    fn apply(&mut self) -> anyhow::Result<Box<dyn IResponse>> {
        let request = self.getRquest();
        let op = request.getOperation();
        match op {
            KindOfOperation::Load => {
                println!("Ok - now data imported from database!");
                let response = LoadDatabaseResponse::build(request);
                return Ok(Box::new(response));
            }
            _ => unimplemented!(),
            // KindOfOperation::Save => {
            //     println!("Ok - now data exported to database!")
            // }
            // KindOfOperation::Delete => {
            //     println!("Ok - now data deleted from database!")
            // }
            // KindOfOperation::Filter => {
            //     println!("Ok - now database data filtered!")
            // }
            // KindOfOperation::Unknown => {
            //     return Err(Error::from(ErrorKind::Unsupported).into());
            // }
        }
    }

    /*
        This function is used to get the request
    */
    fn getRquest(&self) -> &dyn IRequest {
        let request = self.request.as_ref().unwrap();
        request.as_ref()
    }
}

/*
 * This implementation is used to implement the Load struct
 */
impl Database {
    /*
     * This function is used to setup the domain
     */
    pub(crate) fn new(request: Box<dyn IRequest>) -> Self {
        let mut this = Self::default();
        this.request = Some(request);
        this
    }
}
