/// Represents a request to load files from the file system.
///
/// `LoadFileRequest` is used to encapsulate file loading operations, including the list of files
/// to be loaded, the repository type, and the user function to be applied. It implements the
/// `IRequest` interface to be used within the request handling pipeline.
///
/// # Fields
///
/// * `files` - A vector of file paths (as strings) that have been resolved and are ready to be loaded.
/// * `repository` - The type of repository where the files will be stored, specified as `KindOfRepoType`.
/// * `userFunction` - The user-defined function to be applied, specified as `KindOfUserFunction`.
///
/// # Thread Safety
///
/// `LoadFileRequest` implements `Send` and `Sync` traits, making it safe to use across thread boundaries.
///
/// # Example
///
/// ```ignore
/// let request = LoadFileRequest::Build(Some("/data"), &protocol);
/// ```
///
/// # Implementation Details
///
/// - Implements `IDynamic` for type erasure and dynamic dispatch.
/// - Implements `IRequest` to participate in the request handling framework.
/// - The `Build` method constructs a `LoadFileRequest` from protocol configuration and resolves
///   file paths using glob patterns relative to an optional root path.
/// - File resolution is delegated to `CreateFileList`, which handles both absolute paths and glob patterns.
use crate::{ Interfaces::IRequest::IRequest, Protocol::Builder::Protocol };
use function_name::named;
use glob::glob;
use std::{ any::Any, path::PathBuf };
use Common::Interfaces::IDynamic::IDynamic;
use Entities::Interfaces::{ KindOfDataAccessType, KindOfRepoType, KindOfUserFunction };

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
    fn as_any(&self) -> &dyn Any {
        self
    }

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
    pub fn Build(rootpath: Option<&str>, protocol: &Protocol) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("LoadFileRequest::".to_string() + function_name!())]
        );

        let mut this = LoadFileRequest::default();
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
                let mut absolute_path = PathBuf::from(params.to_string());
                if let Some(root) = rootpath {
                    let base = PathBuf::from(String::from(root));
                    absolute_path = base.join(params.to_string());
                }

                let Some(pattern) = absolute_path.to_str() else {
                    return;
                };
                let Ok(files) = glob(pattern) else {
                    return;
                };

                for filename in files.flatten() {
                    self.files.push(filename.to_string_lossy().to_string());
                }
            }
        }
    }
}
