use Entities::Interfaces::IDataRepository::IDataRepository;

pub trait IResponse {
    fn getRepository(&self) -> &dyn IDataRepository;
}
