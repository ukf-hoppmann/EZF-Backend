//! Operation for cache retrieval and internal session cleanup.

use crate::{
    Application::cache::{ current_cache_response, shared_snv_cache, SnvCacheStore },
    Operations::result,
};
use Entities::Data::SnvLoad::{ GetSnvCacheRequest, SnvCacheCommand };
use serde::Serialize;
use UseCases::{
    Interfaces::{ IDataSource::IDataSource, IOperation::IOperation, IResponse::IResponse },
    Protocol::Builder::Protocol,
};

#[derive(Debug, Serialize)]
struct Acknowledgement {
    status: &'static str,
}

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

    fn command(&self) -> Result<SnvCacheCommand, serde_json::Error> {
        serde_json::from_str::<SnvCacheCommand>(&self.params).or_else(|command_error| {
            serde_json
                ::from_str::<GetSnvCacheRequest>(&self.params)
                .map(SnvCacheCommand::Get)
                .map_err(|_| command_error)
        })
    }
}

impl IOperation for GetSnvCacheOperation {
    fn apply(&mut self, user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        match self.command()? {
            SnvCacheCommand::Get(request) => {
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
            SnvCacheCommand::Clear(request) => {
                shared_snv_cache().clear(&request.session_key)?;
                result(&(Acknowledgement { status: "cleared" }))
            }
        }
    }

    fn getDatasource(&self) -> Option<Box<dyn IDataSource>> {
        None
    }

    fn to_op_box(&self) -> Box<dyn IOperation> {
        Box::new(self.clone())
    }
}
