use downcast_rs::{impl_downcast, DowncastSync};
use Entities::Interfaces::IDataRepository::IDataRepository;

pub trait IResponse: DowncastSync {
    fn getRepository(&self) -> &dyn IDataRepository;
}

impl_downcast!(sync IResponse);
