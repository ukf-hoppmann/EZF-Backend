use std::{
    any::Any,
    io::{Error, ErrorKind},
};

use function_name::named;
use Common::Interfaces::IDynamic::IDynamic;

use crate::Interfaces::{IDomain::IDomain, IOperation::IOperation, IResponse::IResponse};

/*
 * This struct represents the sequence manager
 */
#[derive(Default)]
pub(crate) struct SeqManager {
    pub(crate) operation: Option<Box<dyn IOperation>>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for SeqManager {}
unsafe impl Sync for SeqManager {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for SeqManager {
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
impl IDomain for SeqManager {
    /*
     * This function is used to apply the domain
     */
    #[named]
    fn apply(&mut self) -> anyhow::Result<Box<dyn IResponse>> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("SeqManager::".to_string() + function_name!())],
        );

        if self.operation.is_some() {
            return self.operation.as_mut().unwrap().apply();
        }

        Err(Error::from(ErrorKind::Other).into())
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
impl SeqManager {
    /*
     * This function is used to setup the domain
     */
    #[named]
    pub(crate) fn setup(&self, operation: Box<dyn IOperation>) -> Self {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("SeqManager::".to_string() + function_name!())],
        );

        let mut this = Self::default();
        this.domainSetup(operation);
        this
    }

    /*
     * This function is used to setup the domain
     */
    fn domainSetup(&mut self, operation: Box<dyn IOperation>) {
        // TODO setup internals here ...
        self.operation = Some(operation);
    }
}
