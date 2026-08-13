/// Represents a request to save files to a repository.
///
/// `SaveFileRequest` is used to encapsulate file save operations within the application's
/// request/response protocol system. It handles file pattern matching, path resolution,
/// and repository configuration.
///
/// # Fields
///
/// * `files` - A vector of tuples containing (source_file_path, target_location) pairs
/// * `repository` - The type of repository where files will be saved
/// * `userFunction` - The user function context associated with this save operation
///
/// # Thread Safety
///
/// This struct implements `Send` and `Sync` traits, making it safe to share across threads.
///
/// # Example
///
/// ```ignore
/// let protocol = Protocol { /* ... */ };
/// let request = SaveFileRequest::Build(Some("/base/path"), &protocol);
/// ```
///
/// # Implementation Details
///
/// - Implements `IRequest` to integrate with the request processing pipeline
/// - Implements `IDynamic` for type erasure and dynamic type casting
/// - Uses glob patterns to resolve file paths when `KindOfDataAccessType::FILES` is specified
/// - Automatically resolves relative paths against the provided root path
use crate::{ Interfaces::IRequest::IRequest, Protocol::Builder::Protocol };
use function_name::named;
use glob::glob;
use std::{ any::Any, path::PathBuf };
use Common::Interfaces::IDynamic::IDynamic;
use Entities::Interfaces::{ KindOfDataAccessType, KindOfRepoType, KindOfUserFunction };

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
    fn as_any(&self) -> &dyn Any {
        self
    }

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
            &[&("SaveFileRequest::".to_string() + function_name!())]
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
                let Some((pattern, target)) = params.split_once(';') else {
                    return;
                };
                let mut absolute_path = PathBuf::from(pattern.to_string());
                if let Some(root) = rootpath {
                    let base = PathBuf::from(String::from(root));
                    absolute_path = base.join(pattern.to_string());
                }

                let Some(pattern) = absolute_path.to_str() else {
                    return;
                };
                let Ok(files) = glob(pattern) else {
                    return;
                };

                for filename in files.flatten() {
                    self.files.push((filename.to_string_lossy().to_string(), target.to_string()));
                }
            }
        }
    }
}
