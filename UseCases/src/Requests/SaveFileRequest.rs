use crate::{Interfaces::IRequest::IRequest, Operation::KindOfUserFunction};
use function_name::named;
use glob::glob;
use std::{any::Any, path::PathBuf};
use Common::Interfaces::IDynamic::IDynamic;
use Entities::Interfaces::KindOfRepoType;

#[derive(Default)]
pub struct SaveFileRequest {
    pub files: Vec<String>,
    pub repository: KindOfRepoType,
    pub userFunction: KindOfUserFunction,
}

impl IDynamic for SaveFileRequest {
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

impl IRequest for SaveFileRequest {
    fn getOperation(&self) -> crate::Operation::KindOfOperation {
        crate::Operation::KindOfOperation::Save
    }
}

impl SaveFileRequest {
    #[named]
    pub fn Build(rootpath: &str, protocol: &str) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("SaveFileRequest::".to_string() + function_name!())],
        );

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

            if !parsed {
                let tupleOption = token.split_once('=');
                if let Some(tuple) = tupleOption {
                    match tuple.0 {
                        "files" => {
                            let base = PathBuf::from(String::from(rootpath));
                            let absolute_path = base.join(tuple.1.to_string());
                            let files = glob(absolute_path.as_path().as_os_str().to_str().unwrap())
                                .unwrap();
                            for file in files {
                                if file.is_ok() {
                                    let filename = file.unwrap();
                                    request.files.push(filename.to_string_lossy().to_string());
                                }
                            }
                        }
                        _ => (),
                    }
                }
            }
        }

        request
    }
}
