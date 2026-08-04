/// Manages patient-related domain operations with support for both database and custom protocol-based access.
///
/// `PatientManager` acts as a domain manager that coordinates operations across different data access types.
/// It supports plugin-based database operations or custom operation handlers based on the configured protocol.
///
/// # Fields
///
/// * `database` - The name/identifier of the database to use for operations
/// * `operation` - Optional boxed operation handler for non-database access types
///
/// # Thread Safety
///
/// This struct implements `Send` and `Sync` traits to allow safe usage across thread boundaries.
///
/// # Example
///
/// ```ignore
/// let mut manager = PatientManager::default();
/// let configured = manager.setup("my_db", None, &protocol, callback_handler);
/// let response = configured.apply("user123")?;
/// ```
///
/// # Implementation Details
///
/// - For `DATABASE` access types, delegates operations to loaded plugins
/// - For other access types, uses the provided callback handler to build custom operations
/// - Supports cloning with proper deep copying of nested operation boxes
/// - Implements `IDynamic` for runtime type introspection
/// - Implements `IDomain` for domain operation execution
use crate::{
    Interfaces::{ IDomain::IDomain, IOperation::IOperation, IResponse::IResponse },
    Plugin::Factory::BuildOperationHandling,
    Protocol::Builder::Protocol,
};
use function_name::named;
use std::{ any::Any, io::{ Error, ErrorKind } };
use Common::Interfaces::IDynamic::IDynamic;
use Entities::Interfaces::KindOfDataAccessType;

#[derive(Default)]
pub(crate) struct PaatientManager {
    database: String,
    pub(crate) operation: Option<Box<dyn IOperation>>,
}

unsafe impl Send for PaatientManager {}
unsafe impl Sync for PaatientManager {}

impl Clone for PaatientManager {
    fn clone(&self) -> Self {
        Self {
            database: self.database.clone(),
            operation: self.operation.as_ref().map(|operation| operation.to_op_box()),
        }
    }
}

impl IDynamic for PaatientManager {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl IDomain for PaatientManager {
    #[named]
    fn apply(&mut self, user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("PatientManager::".to_string() + function_name!())]
        );

        let default_err = || Err(Error::from(ErrorKind::Other).into());

        let apply_result = match
            crate::Plugin::Factory::with_plugin_by_name(&self.database, |plugin| {
                if !plugin.isLoaded() {
                    return default_err();
                }

                match plugin.getDomain().getOperation() {
                    Some(mut operation) => operation.apply(user),
                    None => default_err(),
                }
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

    fn getOperation(&mut self) -> Option<Box<dyn IOperation>> {
        if let Some(operation) = self.operation.as_ref() {
            return Some(operation.to_op_box());
        }

        None
    }
}

impl PaatientManager {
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
