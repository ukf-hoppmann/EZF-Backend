/// Module for handling variant filter operations.
///
/// This module provides the core infrastructure for building and executing different types of
/// operations within the VariantFilter plugin. It defines the response structure that implements
/// the `IResponse` trait and provides factory functions for creating operation handlers.
///
/// # Operations
///
/// The module supports the following operations:
/// - `SNVLOAD`: Loads SNV (Single Nucleotide Variant) data
/// - `SNVCACHE`: Retrieves cached SNV data
/// - `_`: Unsupported operations (default fallback)
///
/// # Types
///
/// - `VariantFilterResponse`: Wraps a `ResultDataRepository` and implements the `IResponse` trait,
///   providing access to repository data and metadata.
///
/// # Functions
///
/// - `result()`: Serializes a generic value into a `VariantFilterResponse`, converting it to JSON
///   and wrapping it in a repository.
/// - `BuildOperationHandler()`: Factory function that constructs the appropriate operation handler
///   based on the protocol's user function type.
mod GetSnvCache;
mod LoadSnvData;
mod Unsupported;

use Entities::{
    Interfaces::{ IDataRepository::IDataRepository, KindOfUserFunction },
    Repositories::ResultDataRepository::ResultDataRepository,
};
use UseCases::{
    Interfaces::{ IOperation::IOperation, IResponse::IResponse },
    Protocol::Builder::Protocol,
};
use serde::Serialize;

pub(crate) struct VariantFilterResponse {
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

fn result<T: Serialize>(value: &T) -> anyhow::Result<Box<dyn IResponse>> {
    let payload = serde_json::to_string(value)?;
    Ok(
        Box::new(VariantFilterResponse {
            repository: ResultDataRepository::new(&payload),
        })
    )
}

pub(crate) fn BuildOperationHandler(
    _rootpath: Option<&str>,
    protocol: &Protocol
) -> Box<dyn IOperation> {
    match protocol.userfunction {
        KindOfUserFunction::SNVLOAD => Box::new(LoadSnvData::LoadSnvDataOperation::new(protocol)),
        KindOfUserFunction::SNVCACHE => Box::new(GetSnvCache::GetSnvCacheOperation::new(protocol)),
        _ => Box::new(Unsupported::UnsupportedOperation::new(protocol)),
    }
}
