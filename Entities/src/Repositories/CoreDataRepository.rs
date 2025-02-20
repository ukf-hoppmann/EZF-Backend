use crate::{
    Data::PatientCore::PatientCore,
    Interfaces::{IData::IData, IDataRepository::IDataRepository, KindOfRepoType},
};
use ::function_name::named;
use std::any::Any;
use string_builder::Builder;
use Common::Interfaces::IDynamic::IDynamic;

#[derive(Default, Debug)]
pub struct CoreDataRepository {
    pub molgenDbData: Vec<Box<dyn IData>>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for CoreDataRepository {}
unsafe impl Sync for CoreDataRepository {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for CoreDataRepository {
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

impl IDataRepository for CoreDataRepository {
    fn getType(&self) -> KindOfRepoType {
        KindOfRepoType::COREDATAREPO
    }

    #[named]
    fn to_string(&self) -> Option<String> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("CoreDataRepository::".to_string() + function_name!())],
        );

        if !self.molgenDbData.is_empty() {
            let mut builder = Builder::default();
            for item in self.molgenDbData.iter() {
                let dataRef = item.convert().downcast_ref::<PatientCore>();
                if let Some(patient) = dataRef {
                    let substitute = serde_json::to_string(patient);
                    if let Ok(dataStr) = substitute {
                        builder.append(dataStr);
                    }
                }
            }

            if builder.len() > 0 {
                return Some(builder.string().unwrap());
            }
        }

        None
    }
}
