use function_name::named;
use Common::Helper::Functions::readfiletostring;
use Entities::{
    Data::{
        ConfigCore::{ConfigCore, MainConfig},
        PatientCore::PatientCore,
    },
    Interfaces::{IData::IData, IDataRepository::IDataRepository, KindOfRepoType},
    Repositories::{
        ConfigRepository::ConfigRepository, CoreDataRepository::CoreDataRepository,
        TestRepository::TestRepository,
    },
};
use UseCases::{
    Interfaces::{IRequest::IRequest, IResponse::IResponse},
    Requests::LoadFileRequest::LoadFileRequest,
};

/*
 * This struct represents the file response
 */
#[repr(C)]
#[derive(Default)]
pub struct LoadFileResponse {
    /*
     * This field is used to store the repository
     */
    pub(crate) repository: Option<Box<dyn IDataRepository>>,
}

/*
* This implementation is used to implement the Load struct
*/
impl IResponse for LoadFileResponse {
    /*
     * This function is used to get the repository
     */
    fn getRepository(&self) -> &dyn IDataRepository {
        let response = self.repository.as_ref().unwrap();
        response.as_ref()
    }
}

impl LoadFileResponse {
    #[named]
    pub(crate) fn build(request: Box<dyn IRequest>) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("LoadFileResponse::".to_string() + function_name!())],
        );

        let mut this = LoadFileResponse::default();
        let requestRef = request.convert().downcast_ref::<LoadFileRequest>();
        if let Some(request) = requestRef {
            match request.repository {
                KindOfRepoType::COREDATAREPO => {
                    let mut repository = Box::new(CoreDataRepository::default());
                    for filename in request.files.iter() {
                        let readresult = readfiletostring(filename);
                        if let Ok(jsoninput) = readresult {
                            let patientcoreresult = serde_json::from_str::<PatientCore>(&jsoninput);
                            if let Ok(patientcore) = patientcoreresult {
                                repository.molgenDbData.push(Box::new(patientcore));
                            }
                        }
                    }
                    this.repository = Some(repository);
                }
                KindOfRepoType::CONFIGREPO => {
                    let mut repository = Box::new(ConfigRepository::default());
                    for filename in request.files.iter() {
                        let fileresult = readfiletostring(filename);
                        if let Ok(result) = fileresult {
                            let mainConfigResult = serde_json::from_str::<MainConfig>(&result);
                            if let Ok(config) = mainConfigResult {
                                let mut coreConfig = ConfigCore::default();
                                coreConfig.mainConfig = config;
                                repository
                                    .settingsMap
                                    .insert(coreConfig.getType(), Box::new(coreConfig));
                            }
                        }
                    }
                    this.repository = Some(repository);
                }
                KindOfRepoType::TESTREPO => {
                    // for testing only
                    let repository = Box::new(TestRepository::default());
                    this.repository = Some(repository);
                }
                _ => unimplemented!(),
            }
        }

        this
    }
}
