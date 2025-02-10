use crate::{Interfaces::IRequest::IRequest, Operation::KindOfUserFunction};
use function_name::named;
use std::any::Any;
use Common::Interfaces::IDynamic::IDynamic;
use Entities::Interfaces::KindOfRepoType;

#[derive(Default)]
pub struct LoadDatabaseRequest {
    pub sqlQuery: String,
    pub repository: KindOfRepoType,
    pub userFunction: KindOfUserFunction,
}

impl IDynamic for LoadDatabaseRequest {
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

impl IRequest for LoadDatabaseRequest {
    fn getOperation(&self) -> crate::Operation::KindOfOperation {
        crate::Operation::KindOfOperation::Load
    }
}

impl LoadDatabaseRequest {
    #[named]
    pub fn Build(protocol: &str) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("LoadDatabaseRequest::".to_string() + function_name!())],
        );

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
            if KindOfRepoType::Unknown == request.repository {
                let test = token.parse::<KindOfRepoType>();
                if let Ok(val) = test {
                    request.repository = val;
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
