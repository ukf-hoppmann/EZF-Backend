use std::any::Any;

use function_name::named;
use Common::Interfaces::IDynamic::IDynamic;
use Entities::Interfaces::KindOfRepoType;

use crate::{Interfaces::IRequest::IRequest, Operation::KindOfUserFunction};

#[derive(Default)]
pub struct SaveDatabaseRequest {
    pub sqlQuery: String,
    pub repository: KindOfRepoType,
    pub userFunction: KindOfUserFunction,
}

impl IDynamic for SaveDatabaseRequest {
    /*
     * This function returns the plugin as any
     */
    fn as_any(&self) -> &dyn Any {
        self
    }

    /*
     * This function returns the plugin as mutable any
     */
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl IRequest for SaveDatabaseRequest {
    fn getOperation(&self) -> crate::Operation::KindOfOperation {
        crate::Operation::KindOfOperation::Save
    }
}

impl SaveDatabaseRequest {
    #[named]
    pub fn Build(protocol: &str) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("SaveDatabaseRequest::".to_string() + function_name!())],
        );

        let mut request = SaveDatabaseRequest::default();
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
}
