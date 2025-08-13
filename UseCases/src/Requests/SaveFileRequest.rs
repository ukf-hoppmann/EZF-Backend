/// This module imports the `IRequest` trait from the `Interfaces::IRequest` module
/// and the `Protocol` struct from the `Protocol::Builder` module.
/// These imports are likely used to define and handle requests related to saving files.
use crate::{Interfaces::IRequest::IRequest, Protocol::Builder::Protocol};
use function_name::named;
use glob::glob;
use std::{any::Any, path::PathBuf};
use Common::Interfaces::IDynamic::IDynamic;
use Entities::Interfaces::{KindOfDataAccessType, KindOfRepoType, KindOfUserFunction};

#[repr(C)]
#[derive(Default, Debug, Clone, Hash)]
pub struct SaveFileRequest {
    pub files: Vec<(String, String)>,
    pub repository: KindOfRepoType,
    pub userFunction: KindOfUserFunction,
}

unsafe impl Send for SaveFileRequest {}
unsafe impl Sync for SaveFileRequest {}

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

    fn to_box(&self) -> Box<dyn IRequest> {
        let mut this = SaveFileRequest::default();
        this.files = self.files.clone();
        this.repository = self.repository;
        this.userFunction = self.userFunction;
        Box::new(this)
    }
}

impl SaveFileRequest {
    #[named]
    pub fn Build(rootpath: Option<&str>, protocol: &Protocol) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("SaveFileRequest::".to_string() + function_name!())],
        );

        let mut this = SaveFileRequest::default();
        this.userFunction = protocol.userfunction;
        this.repository = protocol.repoType;
        if protocol.accesstype == KindOfDataAccessType::FILES {
            this.CreateFileList(rootpath, &protocol.params);
        }

        this
    }

    fn CreateFileList(&mut self, rootpath: Option<&str>, params: &str) {
        let c = params.chars().nth(0);
        match c {
            Some('[') => {}
            _ => {
                let data = params.split_once(';').unwrap();
                let mut absolute_path = PathBuf::from(data.0.to_string());
                if let Some(root) = rootpath {
                    let base = PathBuf::from(String::from(root));
                    absolute_path = base.join(data.0.to_string());
                }

                let files = glob(absolute_path.as_path().as_os_str().to_str().unwrap()).unwrap();
                for file in files {
                    if file.is_ok() {
                        let filename = file.unwrap();
                        self.files
                            .push((filename.to_string_lossy().to_string(), data.1.to_string()));
                    }
                }
            }
        }
    }
}
