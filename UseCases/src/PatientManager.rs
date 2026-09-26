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
    Plugin::Factory::{ BuildOperationHandling, database_domain_setup },
    Protocol::Builder::Protocol,
};
use function_name::named;
use std::{ any::Any, io::{ Error, ErrorKind } };
use Common::Interfaces::IDynamic::IDynamic;

mod Adapters;
mod Application;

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

/// Reads the patient list through the new application/source boundary.
///
/// This is intentionally independent of the legacy protocol/repository response chain.
pub fn get_patient_list(
    user_id: &str,
    filter_uri: Option<&str>,
) -> anyhow::Result<Vec<Entities::Data::PatientCore::PatientCore>> {
    let request = Application::patient_list::GetPatientListRequest {
        filter_uri: filter_uri.unwrap_or_default().to_owned(),
    };
    let source = Adapters::Reading::Molgen::MolgenPatientSource::default();

    Application::patient_list::get_patient_list_with(&source, user_id, &request)
        .map_err(|error| anyhow::anyhow!(error.to_string()))
}

/// Reads the visible patient row count through the new application/source boundary.
///
/// This is intentionally independent of the legacy `TABLEROWCOUNT` protocol/repository chain.
/// The legacy path remains available for compatibility and regression testing.
pub fn get_patient_row_count(
    user_id: &str,
    filter_uri: Option<&str>,
) -> anyhow::Result<u32> {
    let request = Application::patient_row_count::GetPatientRowCountRequest {
        filter_uri: filter_uri.unwrap_or_default().to_owned(),
    };
    let source = Adapters::Reading::MolgenPatientRowCount::MolgenPatientRowCountSource::default();

    Application::patient_row_count::get_patient_row_count_with(&source, user_id, &request)
        .map_err(|error| anyhow::anyhow!(error.to_string()))
}

/// Persists a patient through the new application/source boundary.
///
/// The legacy SINGLEPATIENT protocol/repository chain remains available for compatibility
/// and is deliberately not removed by this migration slice.
pub fn persist_patient(
    user_id: &str,
    is_new: bool,
    patient: Entities::Data::PatientCore::PatientCore
) -> anyhow::Result<Entities::Data::PatientCore::PatientCore> {
    let request = Application::persist_patient::PersistPatientRequest {
        is_new,
        patient,
    };
    let source = Adapters::Writing::MolgenPatientPersistence::MolgenPatientPersistence::default();

    Application::persist_patient::persist_patient_with(&source, user_id, &request)
        .map_err(|error| anyhow::anyhow!(error.to_string()))
}

/// Persists a user through the new PatientManager application/source boundary.
///
/// The legacy `SINGLEUSER` protocol/repository chain remains available for compatibility and is
/// deliberately not removed by this migration slice.
pub fn persist_user(
    authenticated_user: &str,
    is_system_user: bool,
    system_user: &str,
    user: Entities::Data::UserCore::UserCore
) -> anyhow::Result<()> {
    let request = Application::persist_user::PersistUserRequest {
        is_system_user,
        system_user: system_user.to_owned(),
        authenticated_user: authenticated_user.to_owned(),
        user,
    };
    let source = Adapters::Writing::MolgenUserPersistence::MolgenUserPersistence::default();

    Application::persist_user::persist_user_with(&source, &request)
        .map_err(|error| anyhow::anyhow!(error.to_string()))
}

impl PaatientManager {
    #[named]
    pub(crate) fn setup(
        &self,
        database: &str,
        path: Option<&str>,
        protocol: &Protocol,
        callback: &BuildOperationHandling
    ) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("PatientManager::".to_string() + function_name!())]
        );

        let mut this = Self::default();
        this.database = database.to_string();
        this.domainSetup(path, protocol, callback);
        this
    }

    #[named]
    fn domainSetup(
        &mut self,
        path: Option<&str>,
        protocol: &Protocol,
        callback: &BuildOperationHandling
    ) {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("PatientManager::".to_string() + function_name!())]
        );

        database_domain_setup(path, protocol, &mut self.database, &mut self.operation, callback);
    }
}
