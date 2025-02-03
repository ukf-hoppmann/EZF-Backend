use crate::{Interfaces::IRequest::IRequest, Operation::KindOfUserFunction};

#[derive(Default)]
pub struct SaveFileRequest {
    filename: String,
    userFunction: KindOfUserFunction,
}

impl IRequest for SaveFileRequest {
    fn getOperation(&self) -> crate::Operation::KindOfOperation {
        crate::Operation::KindOfOperation::Save
    }
}

impl SaveFileRequest {
    pub(crate) fn Build(protocol: &str) -> Self {
        BuildFromProtocol(protocol)
    }
}

fn BuildFromProtocol(protocol: &str) -> SaveFileRequest {
    let mut request = SaveFileRequest::default();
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

        if !parsed && request.filename.is_empty() {
            let tupleOption = token.split_once('=');
            if request.filename.is_empty() {
                if let Some(tuple) = tupleOption {
                    match tuple.0 {
                        "filename" => {
                            request.filename = tuple.1.to_string();
                        }
                        _ => (),
                    }
                }
            }
        }
    }

    request
}
