/// Provides builder functions for constructing Protocol instances for various variant filter operations.
///
/// This module contains helper functions that create Protocol objects configured with specific
/// combinations of user functions, repository types, data access types, and operations.
/// These builders are used to initialize the protocol communication layer for different
/// SNV (Single Nucleotide Variant) data operations.
use Entities::Interfaces::{ KindOfDataAccessType, KindOfRepoType, KindOfUserFunction };
use UseCases::{ Operation::KindOfOperation, Protocol::Builder::{ Protocol, ProtocolBuilder } };

pub(crate) fn BuildLoadSnvData(params: &str) -> Protocol {
    ProtocolBuilder::new(
        KindOfUserFunction::SNVLOAD,
        KindOfRepoType::RESULTREPO,
        KindOfDataAccessType::Unknown,
        KindOfOperation::Load,
        params
    ).build()
}

pub(crate) fn BuildGetSnvCache(params: &str) -> Protocol {
    ProtocolBuilder::new(
        KindOfUserFunction::SNVCACHE,
        KindOfRepoType::RESULTREPO,
        KindOfDataAccessType::Unknown,
        KindOfOperation::Load,
        params
    ).build()
}

pub(crate) fn BuildUnsupportedFunction(function: &str) -> Protocol {
    ProtocolBuilder::new(
        KindOfUserFunction::Unknown,
        KindOfRepoType::RESULTREPO,
        KindOfDataAccessType::Unknown,
        KindOfOperation::Load,
        function
    ).build()
}
