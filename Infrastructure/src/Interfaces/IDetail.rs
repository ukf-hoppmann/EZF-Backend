use UseCases::Operation::Action;

pub trait IDetail {
    fn action(&self) -> Action;
}
