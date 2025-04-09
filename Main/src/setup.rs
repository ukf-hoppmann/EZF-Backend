use Common::Helper::Functions::{getHomeDir, to_static_str};
use Entities::{
    Data::ConfigCore::ConfigCore, Interfaces::KindOfDataType,
    Repositories::ConfigRepository::ConfigRepository,
};
use Infrastructure::{BuildOperationHandler, Datasource};
use UseCases::Protocol::GeneralFuncton;

pub(crate) fn prepareStartup() -> bool {
    let mut result = Entities::registerLogger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);

    let protocol = UseCases::GeneralFunctionFactory::CreateProtocol(
        &GeneralFuncton::GetMainConfig.to_string(),
        &format!("deployment/{}", Datasource::PLUGIN_CONFIGFILE),
    );

    let response =
        UseCases::ApplyPatientManager(Some(getHomeDir()), &protocol, BuildOperationHandler);
    if let Ok(response) = response.as_ref() {
        let repositoryRef = response.getRepository();
        if let Some(repository) = repositoryRef.downcast_ref::<ConfigRepository>() {
            for setting in repository.settingsMap.iter() {
                match setting.0 {
                    KindOfDataType::CoreConfig => {
                        if let Some(configCore) = setting.1.downcast_ref::<ConfigCore>() {
                            for module in configCore.mainConfig.modules.clone().into_iter() {
                                result =
                                    result && UseCases::ModuleLoader::Load(to_static_str(module));
                            }
                        }
                    }
                    _ => unreachable!(),
                }
            }
        }
    }

    result
}
