/// A file-based data source implementation that handles file operations.
///
/// The `File` struct implements the `IDataSource` trait and provides
/// functionality for loading and saving files based on the given request.
///
/// # Fields
///
/// * `request` - A boxed dynamic `IRequest` trait object that contains
///   the file operation request details.
///
/// # Examples
///
/// ```rust
/// let file = File::new(request);
/// let response = file.apply("some_context");
/// ```
///
/// # Supported Operations
///
/// * `KindOfOperation::Load` - Loads a file and returns a `LoadFileResponse`
/// * `KindOfOperation::Save` - Saves a file and returns a `SaveFileResponse`
///
/// # Errors
///
/// Returns an error if an unsupported file operation is requested.
use crate::Responses::{ LoadFileResponse::LoadFileResponse, SaveFileResponse::SaveFileResponse };
use function_name::named;
use UseCases::{
    Interfaces::{ IDataSource::IDataSource, IRequest::IRequest, IResponse::IResponse },
    Operation::KindOfOperation,
};

pub struct File {
    pub(crate) request: Box<dyn IRequest>,
}

impl Clone for File {
    fn clone(&self) -> Self {
        Self {
            request: self.request.to_box(),
        }
    }
}

impl IDataSource for File {
    #[named]
    fn apply(&mut self, _: &str) -> anyhow::Result<Box<dyn IResponse>> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&format!("File::{}", function_name!())]
        );

        let request = self.getRequest();
        match request.getOperation() {
            KindOfOperation::Load => Ok(Box::new(LoadFileResponse::build(request.to_box()))),
            KindOfOperation::Save => Ok(Box::new(SaveFileResponse::build(request.to_box()))),
            unsupported => anyhow::bail!("Unsupported file operation: {:?}", unsupported),
        }
    }

    fn getRequest(&self) -> &dyn IRequest {
        self.request.as_ref()
    }

    fn to_src_box(&self) -> Box<dyn IDataSource> {
        Box::new(self.clone())
    }
}

impl File {
    pub fn new(request: Box<dyn IRequest>) -> Self {
        Self { request }
    }
}
