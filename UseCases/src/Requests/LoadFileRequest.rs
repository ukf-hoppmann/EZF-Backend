use crate::{Interfaces::IRequest::IRequest, Operation::KindOfUserFunction};
use function_name::named;
use glob::glob;
use std::{any::Any, path::PathBuf};
use Common::Interfaces::IDynamic::IDynamic;
use Entities::Interfaces::KindOfRepoType;

#[derive(Default)]
pub struct LoadFileRequest {
    pub files: Vec<String>,
    pub repository: KindOfRepoType,
    pub userFunction: KindOfUserFunction,
}

impl IDynamic for LoadFileRequest {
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

impl IRequest for LoadFileRequest {
    fn getOperation(&self) -> crate::Operation::KindOfOperation {
        crate::Operation::KindOfOperation::Load
    }
}

impl LoadFileRequest {
    #[named]
    pub fn Build(rootpath: Option<&str>, protocol: &str) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("LoadFileRequest::".to_string() + function_name!())],
        );

        let mut request = LoadFileRequest::default();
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

            if !parsed {
                let tupleOption = token.split_once('=');
                if let Some(tuple) = tupleOption {
                    match tuple.0 {
                        "files" => {
                            request.CreateFileList(rootpath, tuple.1);
                        }
                        _ => (),
                    }
                }
            }
        }

        request
    }

    fn CreateFileList(&mut self, rootpath: Option<&str>, params: &str) {
        let c = params.chars().nth(0);
        match c {
            Some('[') => {}
            _ => {
                let mut absolute_path = PathBuf::from(params.to_string());
                if let Some(root) = rootpath {
                    let base = PathBuf::from(String::from(root));
                    absolute_path = base.join(params.to_string());
                }

                let files = glob(absolute_path.as_path().as_os_str().to_str().unwrap()).unwrap();
                for file in files {
                    if file.is_ok() {
                        let filename = file.unwrap();
                        self.files.push(filename.to_string_lossy().to_string());
                    }
                }
            }
        }
    }
}
