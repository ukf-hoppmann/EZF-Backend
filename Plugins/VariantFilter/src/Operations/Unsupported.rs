//! Failing operation used for unknown VariantFilter functions.

use UseCases::{
    Interfaces::{
        IDataSource::IDataSource, IOperation::IOperation, IResponse::IResponse,
    },
    Protocol::Builder::Protocol,
};

#[derive(Debug, Clone)]
pub(crate) struct UnsupportedOperation {
    function: String,
}

impl UnsupportedOperation {
    pub(crate) fn new(protocol: &Protocol) -> Self {
        Self {
            function: protocol.params.clone(),
        }
    }
}

impl IOperation for UnsupportedOperation {
    fn apply(&mut self, _user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        Err(anyhow::anyhow!(
            "unsupported VariantFilter function {}",
            self.function
        ))
    }

    fn getDatasource(&self) -> Option<Box<dyn IDataSource>> {
        None
    }

    fn to_op_box(&self) -> Box<dyn IOperation> {
        Box::new(self.clone())
    }
}
