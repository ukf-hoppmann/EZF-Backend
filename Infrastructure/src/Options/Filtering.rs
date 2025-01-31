use UseCases::Operation::Action;

use crate::Interfaces::IDetail::IDetail;

#[derive(Default)]
pub(crate) struct Filtering {}

impl IDetail for Filtering {
    fn action(&self) -> Action {
        Action::Filter
    }
}
