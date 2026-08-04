//! VariantFilter operation factory and response adapter.
//!
//! `VariantFilter::domainSetup` delegates to this module in the same way that
//! `ProcessTracker` delegates to its operation builder. The operation objects
//! are request-scoped and cloneable through `IOperation::to_op_box`.

mod GetSnvCache;
mod LoadSnvData;
mod Unsupported;

use Entities::{
    Interfaces::{IDataRepository::IDataRepository, KindOfUserFunction},
    Repositories::ResultDataRepository::ResultDataRepository,
};
use UseCases::{
    Interfaces::{IOperation::IOperation, IResponse::IResponse},
    Protocol::Builder::Protocol,
};
use serde::Serialize;

struct VariantFilterResponse {
    repository: ResultDataRepository,
}

impl IResponse for VariantFilterResponse {
    fn hasRepository(&self) -> bool {
        true
    }

    fn getRepository(&self) -> &dyn IDataRepository {
        &self.repository
    }
}

pub(crate) fn result<T: Serialize>(value: &T) -> anyhow::Result<Box<dyn IResponse>> {
    let payload = serde_json::to_string(value)?;
    Ok(Box::new(VariantFilterResponse {
        repository: ResultDataRepository::new(&payload),
    }))
}

/// Builds the request-scoped operation represented by a VariantFilter
/// protocol. The signature intentionally mirrors Infrastructure's
/// `BuildOperationHandler`, which is used by ProcessTracker.
pub(crate) fn BuildOperationHandler(
    _rootpath: Option<&str>,
    protocol: &Protocol,
) -> Box<dyn IOperation> {
    match protocol.userfunction {
        KindOfUserFunction::SNVLOAD => Box::new(LoadSnvData::LoadSnvDataOperation::new(protocol)),
        KindOfUserFunction::SNVCACHE => Box::new(GetSnvCache::GetSnvCacheOperation::new(protocol)),
        _ => Box::new(Unsupported::UnsupportedOperation::new(protocol)),
    }
}
