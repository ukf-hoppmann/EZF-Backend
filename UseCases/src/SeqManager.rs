use std::any::Any;

use crate::Interfaces::{IDomain::IDomain, IDynamic::IDynamic, IOperation::IOperation};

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
    fn apply(&mut self) -> bool {
        true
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
