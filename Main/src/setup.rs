use Common::Helper::Functions::getHomeDir;
use Entities::{
    Data::ConfigCore::ConfigCore, Interfaces::KindOfDataType,
    Repositories::ConfigRepository::ConfigRepository,
};
use Infrastructure::{BuildOperationHandler, Datasource};
use UseCases::Protocol::GeneralFuncton;

pub(crate) fn prepareStartup() -> Result<(), std::io::Error> {
    let mut result = Entities::registerLogger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);

    let protocol = UseCases::GeneralFunctionFactory::CreateProtocol(
        &GeneralFuncton::GetMainConfig.to_string(),
        &format!("deployment/{}", Datasource::PLUGIN_CONFIGFILE),
    );

    let response =
        UseCases::ApplyPatientManager(Some(getHomeDir()), &protocol, BuildOperationHandler)?;
    let repositoryRef = response.getRepository();
    if let Some(repository) = repositoryRef.downcast_ref::<ConfigRepository>() {
        for setting in repository.settingsMap.iter() {
            match setting.0 {
                KindOfDataType::CoreConfig => {
                    if let Some(configCore) = setting.1.downcast_ref::<ConfigCore>() {
                        result = result && !configCore.mainConfig.function_modules.is_empty();
                        if result {
                            UserApi::MainConfigFactory::createInstance(&configCore.mainConfig);
                        }
                    }
                }
                _ => unreachable!(),
            }
        }
    }

    if result {
        Ok(())
    } else {
        Err(std::io::Error::from(std::io::ErrorKind::Other).into())
    }
}
