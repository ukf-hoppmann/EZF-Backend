/// Imports necessary traits and modules for patient management operations:
/// - `IDomain`, `IOperation`, and `IResponse` interfaces from the `Interfaces` module,
/// - `BuildOperationHandling` from the `Plugin::Factory` module for operation handling,
/// - `Protocol` builder from the `Protocol::Builder` module for protocol construction.
use crate::{
    Interfaces::{ IDomain::IDomain, IOperation::IOperation, IResponse::IResponse },
    Plugin::Factory::BuildOperationHandling,
    Protocol::Builder::Protocol,
};
use function_name::named;
use std::{ any::Any, io::{ Error, ErrorKind } };
use Common::Interfaces::IDynamic::IDynamic;
use Entities::Interfaces::KindOfDataAccessType;

/*
 * This struct represents the sequence manager
 */
#[derive(Default)]
pub(crate) struct PaatientManager {
    database: String,
    pub(crate) operation: Option<Box<dyn IOperation>>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for PaatientManager {}
unsafe impl Sync for PaatientManager {}

impl Clone for PaatientManager {
    fn clone(&self) -> Self {
        let mut clonedOperation = None;
        if self.operation.is_some() {
            clonedOperation = Some(self.operation.as_ref().unwrap().to_op_box());
        }

        Self {
            database: self.database.clone(),
            operation: clonedOperation,
        }
    }
}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for PaatientManager {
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

/*
 * This implementation is used to implement the IDomain trait
 */
impl IDomain for PaatientManager {
    /*
     * This function is used to apply the domain
     */
    #[named]
    fn apply(&mut self, user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("PatientManager::".to_string() + function_name!())]
        );

        let default_err = || Err(Error::from(ErrorKind::Other).into());

        // if self.database.is_empty() {
        //     return match self.operation.as_mut() {
        //         Some(op) => op.apply(user),
        //         None => default_err(),
        //     };
        // }

        let apply_result = match
            crate::Plugin::Factory::with_plugin_by_name(&self.database, |plugin| {
                if !plugin.isLoaded() {
                    return default_err();
                }

                let mut binding = plugin.getDomain().getOperation();
                let Some(_) = binding.as_mut() else {
                    return default_err();
                };

                binding.unwrap().as_mut().apply(user)
            })
        {
            Some(result) => result,
            None =>
                match self.operation.as_mut() {
                    Some(op) => op.apply(user),
                    None => default_err(),
                }
        };

        apply_result
    }

    /*
        This function get the operation interface
    */
    fn getOperation(&mut self) -> Option<Box<dyn IOperation>> {
        if let Some(operation) = self.operation.as_ref() {
            return Some(operation.to_op_box());
        }

        None
    }
}

/*
 * This implementation is used to implement the SeqManager struct
 */
impl PaatientManager {
    /*
     * This function is used to setup the domain
     */
    #[named]
    pub(crate) fn setup(
        &self,
        database: &str,
        path: Option<&str>,
        protocol: &Protocol,
        callbackHandler: BuildOperationHandling
    ) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("PatientManager::".to_string() + function_name!())]
        );

        let mut this = Self::default();
        this.database = database.to_string();
        this.domainSetup(path, protocol, callbackHandler);
        this
    }

    /*
     * This function is used to setup the domain
     */
    #[named]
    fn domainSetup(
        &mut self,
        path: Option<&str>,
        protocol: &Protocol,
        callbackHandler: BuildOperationHandling
    ) {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("PatientManager::".to_string() + function_name!())]
        );

        if protocol.accesstype == KindOfDataAccessType::DATABASE {
            let paramsRef = protocol.params.split_once('|');
            if let Some(params) = paramsRef {
                self.database = params.0.to_string();

                let plugin_dir = crate
                    ::GetPluginDatabaseConfigPath(&self.database)
                    .to_string_lossy()
                    .to_string();

                let _ = crate::Plugin::Factory
                    ::load_plugin_if_missing(&self.database, &plugin_dir)
                    .is_ok();

                let _ = crate::Plugin::Factory::with_plugin_by_name(&self.database, |plugin| {
                    if plugin.isLoaded() {
                        let mut protocol = protocol.clone();
                        protocol.params = params.1.to_string();
                        plugin.domainSetup(None, &protocol);
                    }
                });
            }
        } else {
            let operation = callbackHandler(path, protocol);
            self.operation = Some(operation);
        }
    }
}
