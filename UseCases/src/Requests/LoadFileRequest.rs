use crate::Interfaces::IRequest::IRequest;
use function_name::named;
use glob::glob;
use std::{any::Any, path::PathBuf};
use Common::Interfaces::IDynamic::IDynamic;
use Entities::{
    Interfaces::{KindOfDataAccessType, KindOfRepoType, KindOfUserFunction},
    Protocol::Parser::parseProtocol,
};

#[repr(C)]
#[derive(Default, Debug, Clone)]
pub struct LoadFileRequest {
    pub files: Vec<String>,
    pub repository: KindOfRepoType,
    pub userFunction: KindOfUserFunction,
}

unsafe impl Send for LoadFileRequest {}
unsafe impl Sync for LoadFileRequest {}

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

    fn to_box(&self) -> Box<dyn IRequest> {
        let mut this = LoadFileRequest::default();
        this.files = self.files.clone();
        this.repository = self.repository;
        this.userFunction = self.userFunction;
        Box::new(this)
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

        let mut this = LoadFileRequest::default();
        let protocolRef = parseProtocol(protocol);
        if let Some(protocol) = protocolRef.as_ref() {
            this.userFunction = protocol.userfunction;
            this.repository = protocol.repoType;
            if protocol.accesstype == KindOfDataAccessType::FILES {
                this.CreateFileList(rootpath, &protocol.params);
            }
        }

        this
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
