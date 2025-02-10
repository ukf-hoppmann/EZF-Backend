use crate::Interfaces::IRequest::IRequest;
use function_name::named;
use glob::glob;
use std::{any::Any, path::PathBuf};
use Common::Interfaces::IDynamic::IDynamic;
use Entities::{
    Interfaces::{KindOfDataAccessType, KindOfRepoType, KindOfUserFunction},
    Protocol::Parser::parseProtocol,
};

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
    pub fn Build(rootpath: Option<&str>, protocol: &str) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("SaveFileRequest::".to_string() + function_name!())],
        );

        let mut request = SaveFileRequest::default();
        let protocolRef = parseProtocol(protocol);
        if let Some(protocol) = protocolRef.as_ref() {
            request.userFunction = protocol.userfunction;
            request.repository = protocol.repoType;
            if protocol.accesstype == KindOfDataAccessType::FILES {
                request.CreateFileList(rootpath, &protocol.params);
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
