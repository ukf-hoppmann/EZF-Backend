use crate::{
    Data::ConfigCore::ConfigCore,
    Interfaces::{IData::IData, IDataRepository::IDataRepository, KindOfDataType, KindOfRepoType},
};
use ::function_name::named;
use std::{any::Any, collections::HashMap};
use string_builder::Builder;
use Common::Interfaces::IDynamic::IDynamic;

#[derive(Default)]
pub struct ConfigRepository {
    pub settingsMap: HashMap<KindOfDataType, Box<dyn IData>>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for ConfigRepository {}
unsafe impl Sync for ConfigRepository {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for ConfigRepository {
    /*
     * This function returns the plugin as any
     */
    fn as_any(&self) -> &dyn Any {
        self
    }

    /*
     * This function returns the plugin as mutable any
     */
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl IDataRepository for ConfigRepository {
    fn getType(&self) -> KindOfRepoType {
        KindOfRepoType::CONFIGREPO
    }

    #[named]
    fn to_string(&self) -> Option<String> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("ConfigRepository::".to_string() + function_name!())],
        );

        if !self.settingsMap.is_empty() {
            let mut builder = Builder::default();
            for item in self.settingsMap.iter() {
                match item.0 {
                    KindOfDataType::CoreConfig => {
                        let dataRef = item.1.convert().downcast_ref::<ConfigCore>();
                        if let Some(config) = dataRef {
                            let substitute = serde_json::to_string(config);
                            if let Ok(dataStr) = substitute {
                                builder.append(dataStr);
                            }
                        }
                    }
                    _ => unimplemented!(),
                }
            }

            if builder.len() > 0 {
                return Some(builder.string().unwrap());
            }
        }

        None
    }
}
