use UseCases::Operation::Action;

use crate::Interfaces::IDetail::IDetail;

#[derive(Default)]
pub(crate) struct Deleting {}

impl IDetail for Deleting {
    fn action(&self) -> Action {
        Action::Delete
    }
}
