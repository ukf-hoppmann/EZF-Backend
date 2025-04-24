use Common::Helper::Functions::{getHomeDir, to_static_str};
use Entities::{
    Data::ConfigCore::ConfigCore, Interfaces::KindOfDataType,
    Repositories::ConfigRepository::ConfigRepository,
};
use Infrastructure::{BuildOperationHandler, Datasource};
use UseCases::Protocol::GeneralFuncton;

pub(crate) fn prepareStartup() -> Result<(), std::io::Error> {
    let protocol = UseCases::GeneralFunctionFactory::CreateProtocol(
        &GeneralFuncton::GetMainConfig.to_string(),
        &format!("deployment/{}", Datasource::PLUGIN_CONFIGFILE),
    );

    let mut result = false;
    let mut loglevel = Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL.to_string();

    let response =
        UseCases::ApplyPatientManager(Some(getHomeDir()), &protocol, BuildOperationHandler)?;
    let repositoryRef = response.getRepository();
    if let Some(repository) = repositoryRef.downcast_ref::<ConfigRepository>() {
        for setting in repository.settingsMap.iter() {
            match setting.0 {
                KindOfDataType::CoreConfig => {
                    if let Some(configCore) = setting.1.downcast_ref::<ConfigCore>() {
                        result = !configCore.mainConfig.function_modules.is_empty();
                        if result {
                            loglevel = configCore.mainConfig.loglevel.clone();
                            UserApi::MainConfigFactory::createInstance(&configCore.mainConfig);
                        }
                    }
                }
                _ => unreachable!(),
            }
        }
    }

    result = result && Entities::registerLogger(to_static_str(loglevel));

    if result {
        Ok(())
    } else {
        Err(std::io::Error::from(std::io::ErrorKind::Other).into())
    }
}
