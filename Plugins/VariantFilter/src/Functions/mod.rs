//! VariantFilter function dispatch modelled after the ProcessTracker factory.

pub(crate) mod Builder;

pub(crate) mod FunctionFactory {
    use UseCases::Protocol::{Builder::Protocol, VariantFilterFuncton};

    /// Builds the protocol for one of the two externally configured
    /// VariantFilter functions.
    pub(crate) fn CreateProtocol(function: &str, params: &str) -> Protocol {
        match function.parse::<VariantFilterFuncton>() {
            Ok(VariantFilterFuncton::LoadSnvData) => super::Builder::BuildLoadSnvData(params),
            Ok(VariantFilterFuncton::GetSnvCache) => super::Builder::BuildGetSnvCache(params),
            Err(_) => super::Builder::BuildUnsupportedFunction(function),
        }
    }
}
