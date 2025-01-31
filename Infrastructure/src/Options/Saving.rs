use UseCases::Operation::Action;

use crate::Interfaces::IDetail::IDetail;

#[derive(Default)]
pub(crate) struct Saving {}

impl IDetail for Saving {
    fn action(&self) -> Action {
        Action::Save
    }
}
