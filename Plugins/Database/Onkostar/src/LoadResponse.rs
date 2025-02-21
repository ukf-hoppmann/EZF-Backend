use diesel::MysqlConnection;
use function_name::named;
use uuid::Uuid;
use Entities::{
    Data::PatientCore::{Identifier, PatientCore},
    Interfaces::{IDataRepository::IDataRepository, KindOfRepoType},
    Repositories::{CoreDataRepository::CoreDataRepository, TestRepository::TestRepository},
};
use UseCases::{
    Interfaces::{IRequest::IRequest, IResponse::IResponse},
    Requests::LoadDatabaseRequest::LoadDatabaseRequest,
};

/*
 * This struct represents the database response
 */
#[derive(Default)]
pub(crate) struct LoadResponse {
    /*
     * This field is used to store the repository
     */
    pub(crate) repository: Option<Box<dyn IDataRepository>>,
}

/*
* This implementation is used to implement the Load struct
*/
impl IResponse for LoadResponse {
    /*
     * This function is used to get the repository
     */
    fn getRepository(&self) -> &dyn IDataRepository {
        let response = self.repository.as_ref().unwrap();
        response.as_ref()
    }
}

impl LoadResponse {
    #[named]
    pub(crate) fn build(connector: &mut MysqlConnection, requestRef: Box<dyn IRequest>) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("LoadResponse::".to_string() + function_name!())],
        );

        let mut this = LoadResponse::default();
        let requestOption = requestRef
            .as_ref()
            .convert()
            .downcast_ref::<LoadDatabaseRequest>();
        if let Some(request) = requestOption {
            // let connectorRef = connection as *const MysqlConnection as *mut MysqlConnection;
            // if let Some(connector) = unsafe { connectorRef.as_mut() } {
            match request.repository {
                KindOfRepoType::COREDATAREPO => {
                    // TODO gko implement the data access here ...
                    let mut repository = Box::new(CoreDataRepository::default());
                    let result = crate::DataAccess::PatientReader::loadPizList(None, connector);
                    if result.is_some() {
                        let convertResult = serde_json::from_str::<
                            crate::DataAccess::PatientReader::Patients,
                        >(result.as_ref().unwrap());
                        if let Ok(conversion) = convertResult {
                            for value in conversion.identifier.pizlist.into_iter() {
                                let mut patientCore = PatientCore::default();
                                patientCore.identifiers.push(Identifier {
                                    id: Uuid::default(),
                                    identifierType: "piz".to_string(),
                                    value,
                                });
                                repository.molgenDbData.push(Box::new(patientCore));
                            }
                        }
                    }

                    this.repository = Some(repository);
                }
                KindOfRepoType::TESTREPO => {
                    let repository = Box::new(TestRepository::default());
                    this.repository = Some(repository);
                }

                _ => unimplemented!(),
            }
            //            }
        }

        this
    }
}
