use crate::Interfaces::{KindOfDataAccessType, KindOfRepoType, KindOfUserFunction};

use super::Builder::{Protocol, ProtocolBuilder};

pub fn parseProtocol(protocol: &str) -> Option<Protocol> {
    let mut userfunction: KindOfUserFunction = KindOfUserFunction::Unknown;
    let mut repoType: KindOfRepoType = KindOfRepoType::Unknown;
    let mut accesstype: KindOfDataAccessType = KindOfDataAccessType::Unknown;
    let mut params = String::default();

    let tokens: Vec<_> = protocol.split('|').collect();
    for token in tokens {
        if KindOfUserFunction::Unknown == userfunction {
            let test = token.to_uppercase().parse::<KindOfUserFunction>();
            if let Ok(val) = test {
                userfunction = val;
            }
        }

        if KindOfRepoType::Unknown == repoType {
            let test = token.to_uppercase().parse::<KindOfRepoType>();
            if let Ok(val) = test {
                repoType = val;
            }
        }

        if KindOfDataAccessType::Unknown == accesstype {
            let tupleOption = token.split_once('=');
            if let Some(tuple) = tupleOption {
                params = tuple.1.to_string();
                let test = tuple.0.to_uppercase().parse::<KindOfDataAccessType>();
                if let Ok(val) = test {
                    match val {
                        KindOfDataAccessType::FILES => {
                            accesstype = val;
                        }
                        KindOfDataAccessType::QUERIES => {
                            accesstype = val;
                        }
                        _ => (),
                    }
                }
            }
        }
    }

    if accesstype != KindOfDataAccessType::Unknown
        && repoType != KindOfRepoType::Unknown
        && userfunction != KindOfUserFunction::Unknown
        && !params.is_empty()
    {
        let protocolBuilder = ProtocolBuilder::new(userfunction, repoType, accesstype, &params);
        let protocol = protocolBuilder.build();
        return Some(protocol);
    }

    None
}
