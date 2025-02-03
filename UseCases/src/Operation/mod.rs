pub(crate) mod Delete;
pub(crate) mod Filter;
pub(crate) mod Load;
pub(crate) mod Persist;

pub enum Action {
    Unknown = 0x0,
    Load = 0x1,
    Save = 0x2,
    Delete = 0x3,
    Filter = 0x4,
}
