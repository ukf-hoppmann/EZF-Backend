use UseCases::Operation::Action;

use crate::Interfaces::IDetail::IDetail;

#[derive(Default)]
pub(crate) struct Loading {}

impl IDetail for Loading {
    fn action(&self) -> Action {
        Action::Load
    }
}
