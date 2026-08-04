//! Operation for the externally configured `LoadSnvData` function.

use crate::{
    Application::{
        cache::shared_snv_cache,
        load::{load_snvs_with, LoadSnvDataRequest},
        source::MolgenSnvSource,
    },
    Operations::result,
};
use UseCases::{
    Interfaces::{
        IDataSource::IDataSource, IOperation::IOperation, IResponse::IResponse,
    },
    Protocol::Builder::Protocol,
};

#[derive(Debug, Clone)]
pub(crate) struct LoadSnvDataOperation {
    params: String,
}

impl LoadSnvDataOperation {
    pub(crate) fn new(protocol: &Protocol) -> Self {
        Self {
            params: protocol.params.clone(),
        }
    }
}

impl IOperation for LoadSnvDataOperation {
    fn apply(&mut self, user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        let request = serde_json::from_str::<LoadSnvDataRequest>(&self.params)?;
        let response = load_snvs_with(
            &MolgenSnvSource,
            shared_snv_cache(),
            &request,
            user,
        )?;
        result(&response)
    }

    fn getDatasource(&self) -> Option<Box<dyn IDataSource>> {
        None
    }

    fn to_op_box(&self) -> Box<dyn IOperation> {
        Box::new(self.clone())
    }
}
