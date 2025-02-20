use crate::{
    Data::Error::Error,
    Interfaces::{IData::IData, IDataRepository::IDataRepository, KindOfRepoType},
};
use ::function_name::named;
use std::any::Any;
use Common::Interfaces::IDynamic::IDynamic;

#[derive(Default)]
pub struct ErrorRepository {
    pub error: Option<Box<dyn IData>>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for ErrorRepository {}
unsafe impl Sync for ErrorRepository {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for ErrorRepository {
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

impl IDataRepository for ErrorRepository {
    fn getType(&self) -> KindOfRepoType {
        KindOfRepoType::ERRORREPO
    }

    #[named]
    fn to_string(&self) -> Option<String> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("ErrorRepository::".to_string() + function_name!())],
        );

        if self.error.is_some() {
            let error = self
                .error
                .as_ref()
                .unwrap()
                .convert()
                .downcast_ref::<Error>();
            if let Some(err) = error {
                return Some(err.error.clone());
            }
        }

        None
    }
}

impl ErrorRepository {
    pub fn new(error: &str) -> Self {
        let mut this = ErrorRepository::default();
        this.error = Some(Box::new(Error::new(error)));
        this
    }
}
