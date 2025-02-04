use Common::Interfaces::IDynamic::IDynamic;

use crate::Operation::{KindOfOperation, Optionals};

pub trait IRequest: IDynamic {
    fn getOperation(&self) -> KindOfOperation {
        KindOfOperation::Unknown
    }
    fn getOptionals(&self) -> Option<Optionals> {
        None
    }
}
