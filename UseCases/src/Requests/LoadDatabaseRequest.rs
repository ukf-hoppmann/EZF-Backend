use crate::{Interfaces::IRequest::IRequest, Operation::KindOfUserFunction};

#[derive(Default)]
pub struct LoadDatabaseRequest {
    sqlQuery: String,
    userFunction: KindOfUserFunction,
}

impl IRequest for LoadDatabaseRequest {
    fn getOperation(&self) -> crate::Operation::KindOfOperation {
        crate::Operation::KindOfOperation::Load
    }
}

impl LoadDatabaseRequest {
    pub fn Build(protocol: &str) -> Self {
        BuildFromProtocol(protocol)
    }
}

fn BuildFromProtocol(protocol: &str) -> LoadDatabaseRequest {
    let mut request = LoadDatabaseRequest::default();
    let tokens: Vec<_> = protocol.split('|').collect();
    for token in tokens {
        let mut parsed = false;
        if KindOfUserFunction::Unknown == request.userFunction {
            let test = token.parse::<KindOfUserFunction>();
            if let Ok(val) = test {
                request.userFunction = val;
                parsed = true;
            }
        }

        if !parsed && request.sqlQuery.is_empty() {
            let tupleOption = token.split_once('=');
            if request.sqlQuery.is_empty() {
                if let Some(tuple) = tupleOption {
                    match tuple.0 {
                        "sql" => {
                            request.sqlQuery = tuple.1.to_string();
                        }
                        _ => (),
                    }
                }
            }
        }
    }

    request
}
