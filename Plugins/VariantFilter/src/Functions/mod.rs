/// Factory module for creating protocol instances based on function names and parameters.
///
/// # Functions
///
/// ## `CreateProtocol`
///
/// Creates a `Protocol` instance by parsing the provided function name and building
/// the corresponding protocol with the given parameters.
///
/// # Arguments
///
/// * `function` - A string slice representing the name of the function to create
/// * `params` - A string slice containing the parameters needed to build the protocol
///
/// # Returns
///
/// Returns a `Protocol` instance configured for the specified function.
///
/// # Behavior
///
/// - If `function` successfully parses as `LoadSnvData`, builds a LoadSnvData protocol
/// - If `function` successfully parses as `GetSnvCache`, builds a GetSnvCache protocol
/// - If `function` fails to parse, builds an UnsupportedFunction protocol with the original function name
///
/// # Example
///
/// ```ignore
/// let protocol = CreateProtocol("LoadSnvData", "param1,param2");
/// ```
pub(crate) mod Builder;

pub(crate) mod FunctionFactory {
    use UseCases::Protocol::{ Builder::Protocol, VariantFilterFuncton };

    pub(crate) fn CreateProtocol(function: &str, params: &str) -> Protocol {
        match function.parse::<VariantFilterFuncton>() {
            Ok(VariantFilterFuncton::LoadSnvData) => super::Builder::BuildLoadSnvData(params),
            Ok(VariantFilterFuncton::GetSnvCache) => super::Builder::BuildGetSnvCache(params),
            Err(_) => super::Builder::BuildUnsupportedFunction(function),
        }
    }
}
