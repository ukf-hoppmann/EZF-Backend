use crate::Operation::{KindOfOperation, Optionals};

pub trait IRequest {
    fn getOperation(&self) -> KindOfOperation {
        KindOfOperation::Unknown
    }
    fn getOptionals(&self) -> Option<Optionals> {
        None
    }
}
