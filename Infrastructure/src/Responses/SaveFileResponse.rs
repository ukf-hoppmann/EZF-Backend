/// Represents the response for saving a file operation.
///
/// # Fields
///
/// * `repository` - An optional boxed trait object implementing `IDataRepository`, used to store the repository associated with the response.
///
/// # Implements
///
/// * `IResponse` - Provides access to the underlying repository.
///
/// # Methods
///
/// * `build(request: Box<dyn IRequest>) -> Self` - Constructs a `SaveFileResponse` from a given request. Decodes base64-encoded file data from the request, writes it to a file, and updates the repository with the result.
///
/// # Usage
///
/// This struct is typically used as a response object in use cases where files are saved and the result needs to be encapsulated along with repository information.
use base64::{engine::general_purpose, Engine};
use function_name::named;
use uuid::Uuid;
use Common::Helper::Functions::writefilefromstring;
use Entities::{
    Data::Result::ResultData,
    Interfaces::{IDataRepository::IDataRepository, KindOfRepoType},
    Repositories::ResultDataRepository::ResultDataRepository,
};
use UseCases::{
    Interfaces::{IRequest::IRequest, IResponse::IResponse},
    Requests::SaveFileRequest::SaveFileRequest,
};

/*
 * This struct represents the file response
 */
#[repr(C)]
#[derive(Default)]
pub struct SaveFileResponse {
    /*
     * This field is used to store the repository
     */
    pub(crate) repository: Option<Box<dyn IDataRepository>>,
}

/*
* This implementation is used to implement the Load struct
*/
impl IResponse for SaveFileResponse {
    /*
     * This function is used to get the repository
     */
    fn getRepository(&self) -> &dyn IDataRepository {
        let response = self.repository.as_ref().unwrap();
        response.as_ref()
    }
}

impl SaveFileResponse {
    #[named]
    pub(crate) fn build(request: Box<dyn IRequest>) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("SaveFileResponse::".to_string() + function_name!())],
        );

        let mut this = SaveFileResponse::default();
        let requestRef = request.convert().downcast_ref::<SaveFileRequest>();
        if let Some(request) = requestRef {
            match request.repository {
                KindOfRepoType::CONFIGUSERGROUPREPO => {
                    let mut repository = Box::new(ResultDataRepository::default());
                    for data in request.files.iter() {
                        let decodedStr = general_purpose::STANDARD.decode(&data.1);
                        if let Ok(decoded) = decodedStr {
                            let json = String::from_utf8(decoded).unwrap();
                            let fileresult = writefilefromstring(&data.0, &json);
                            if let Ok(result) = fileresult {
                                let resultData = Box::new(ResultData {
                                    id: Uuid::default(),
                                    result: result.to_string(),
                                });
                                repository.result = Some(resultData);
                            }
                        }
                    }
                    this.repository = Some(repository);
                }
                _ => unimplemented!(),
            }
        }

        this
    }
}
