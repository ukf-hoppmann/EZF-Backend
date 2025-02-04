use std::{
    any::Any,
    io::{Error, ErrorKind},
};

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
    fn apply(&mut self) -> anyhow::Result<Box<dyn IResponse>> {
        if self.operation.is_some() {
            return self.operation.as_mut().unwrap().apply();
        }

        Err(Error::from(ErrorKind::Other).into())
    }
}

/*
 * This implementation is used to implement the SeqManager struct
 */
impl SeqManager {
    /*
     * This function is used to setup the domain
     */
    pub(crate) fn setup(&self, operation: Box<dyn IOperation>) -> Self {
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
