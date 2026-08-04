//! Protocol builders for the externally mapped VariantFilter functions.

use Entities::Interfaces::{KindOfDataAccessType, KindOfRepoType, KindOfUserFunction};
use UseCases::{
    Operation::KindOfOperation,
    Protocol::Builder::{Protocol, ProtocolBuilder},
};

pub(crate) fn BuildLoadSnvData(params: &str) -> Protocol {
    ProtocolBuilder::new(
        KindOfUserFunction::SNVLOAD,
        KindOfRepoType::RESULTREPO,
        KindOfDataAccessType::Unknown,
        KindOfOperation::Load,
        params,
    )
    .build()
}

pub(crate) fn BuildGetSnvCache(params: &str) -> Protocol {
    ProtocolBuilder::new(
        KindOfUserFunction::SNVCACHE,
        KindOfRepoType::RESULTREPO,
        KindOfDataAccessType::Unknown,
        KindOfOperation::Load,
        params,
    )
    .build()
}

pub(crate) fn BuildUnsupportedFunction(function: &str) -> Protocol {
    ProtocolBuilder::new(
        KindOfUserFunction::Unknown,
        KindOfRepoType::RESULTREPO,
        KindOfDataAccessType::Unknown,
        KindOfOperation::Load,
        function,
    )
    .build()
}
