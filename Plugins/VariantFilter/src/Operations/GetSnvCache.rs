/// Handles retrieval of session-scoped SNV (Single Nucleotide Variant) cache data.
///
/// Cache removal is not exposed through the function protocol or REST API. The
/// backend broadcasts a generic `IPlugin::on_session_closed` lifecycle event,
/// and `VariantFilter` clears its own session state in that callback.
use crate::{
    Application::cache::{ current_cache_response, shared_snv_cache },
    Operations::result,
};
use Entities::Data::SnvLoad::GetSnvCacheRequest;
use UseCases::{
    Interfaces::{ IDataSource::IDataSource, IOperation::IOperation, IResponse::IResponse },
    Protocol::Builder::Protocol,
};

#[derive(Debug, Clone)]
pub(crate) struct GetSnvCacheOperation {
    params: String,
}

impl GetSnvCacheOperation {
    pub(crate) fn new(protocol: &Protocol) -> Self {
        Self {
            params: protocol.params.clone(),
        }
    }

    fn request(&self) -> Result<GetSnvCacheRequest, serde_json::Error> {
        serde_json::from_str(&self.params)
    }
}

impl IOperation for GetSnvCacheOperation {
    fn apply(&mut self, user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        let request = self.request()?;
        if request.user_id != user {
            return Err(
                anyhow::anyhow!("SNV load session owner does not match authenticated user")
            );
        }

        let cache = current_cache_response(
            shared_snv_cache(),
            &request.session_key,
            &request.user_id
        )?;
        result(&cache)
    }

    fn getDatasource(&self) -> Option<Box<dyn IDataSource>> {
        None
    }

    fn to_op_box(&self) -> Box<dyn IOperation> {
        Box::new(self.clone())
    }
}
