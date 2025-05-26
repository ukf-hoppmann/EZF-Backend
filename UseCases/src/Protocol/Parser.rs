/// Imports the `Protocol` and `ProtocolBuilder` types from the `Builder` module in the parent directory.
///
/// These types are used for constructing and representing protocol-related data structures within the parser.
use super::Builder::{Protocol, ProtocolBuilder};
use crate::Interfaces::{KindOfDataAccessType, KindOfRepoType, KindOfUserFunction};

pub fn parseProtocol(protocol: &str) -> Option<Protocol> {
    let mut userfunction: KindOfUserFunction = KindOfUserFunction::Unknown;
    let mut repoType: KindOfRepoType = KindOfRepoType::Unknown;
    let mut accesstype: KindOfDataAccessType = KindOfDataAccessType::Unknown;
    let mut operation = String::default();
    let mut params = String::default();

    let tokens: Vec<_> = protocol.split('|').collect();
    for token in tokens {
        if KindOfUserFunction::Unknown == userfunction {
            let test = token.to_uppercase().parse::<KindOfUserFunction>();
            if let Ok(val) = test {
                userfunction = val;
                continue;
            }
        }

        if KindOfRepoType::Unknown == repoType {
            let test = token.to_uppercase().parse::<KindOfRepoType>();
            if let Ok(val) = test {
                repoType = val;
                continue;
            }
        }

        if KindOfDataAccessType::Unknown == accesstype {
            let test = token.to_uppercase().parse::<KindOfDataAccessType>();
            if let Ok(val) = test {
                accesstype = val;
                continue;
            }
        }

        if operation.is_empty() {
            let tupleOption = token.split_once('=');
            if let Some(tuple) = tupleOption {
                params = tuple.1.to_string();
                operation = tuple.0.to_string();
            }
        }
    }

    if accesstype != KindOfDataAccessType::Unknown
        && repoType != KindOfRepoType::Unknown
        && userfunction != KindOfUserFunction::Unknown
        && !operation.is_empty()
        && !params.is_empty()
    {
        let protocolBuilder =
            ProtocolBuilder::new(userfunction, repoType, accesstype, &operation, &params);
        let protocol = protocolBuilder.build();
        return Some(protocol);
    }

    None
}
