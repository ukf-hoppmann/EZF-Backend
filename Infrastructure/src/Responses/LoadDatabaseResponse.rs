use Entities::{
    CoreDataRepository::CoreDataRepository::CoreDataRepository,
    Interfaces::{IDataRepository::IDataRepository, KindOfRepoType},
};
use UseCases::{
    Interfaces::{IRequest::IRequest, IResponse::IResponse},
    Requests::LoadDatabaseRequest::LoadDatabaseRequest,
};

/*
 * This struct represents the database response
 */
#[derive(Default)]
pub(crate) struct LoadDatabaseResponse {
    /*
     * This field is used to store the repository
     */
    pub(crate) repository: Option<Box<dyn IDataRepository>>,
}

/*
* This implementation is used to implement the Load struct
*/
impl IResponse for LoadDatabaseResponse {
    /*
     * This function is used to get the repository
     */
    fn getRepository(&self) -> &dyn IDataRepository {
        let response = self.repository.as_ref().unwrap();
        response.as_ref()
    }
}

impl LoadDatabaseResponse {
    pub(crate) fn build(request: &dyn IRequest) -> Self {
        let mut this = LoadDatabaseResponse::default();
        let requestRef = request.convert().downcast_ref::<LoadDatabaseRequest>();
        if let Some(request) = requestRef {
            match request.repository {
                KindOfRepoType::CoreDataRepo => {
                    // TODO gko here is the database access
                    let repository = Box::new(CoreDataRepository::default());
                    this.repository = Some(repository);
                }
                _ => unimplemented!(),
            }
        }

        this
    }
}
