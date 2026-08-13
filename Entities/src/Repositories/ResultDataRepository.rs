/// Repository implementation for storing and serializing a single result data item.
///
/// This type wraps an optional boxed [`IData`] instance and exposes it through
/// the [`IDataRepository`] interface. It is serializable and deserializable via
/// `serde`, and supports trait-object serialization through `typetag`.
///
/// # Fields
///
/// * `result` - The optional result payload stored as a boxed [`IData`] trait object.
////
/// Returns the repository kind represented by this implementation.
///
/// # Returns
///
/// [`KindOfRepoType::RESULTREPO`], identifying this repository as a result repository.
///
/// Serializes the repository or its inner result value to JSON.
///
/// # Parameters
///
/// * `inner` - If `true`, serializes only the inner `result` field; otherwise,
///   serializes the entire repository object.
///
/// # Returns
///
/// A `serde_json` result containing the serialized JSON string on success.
///
/// Creates a new [`ResultDataRepository`] containing a [`ResultData`] value.
///
/// # Parameters
///
/// * `result` - The string value used to construct the inner [`ResultData`].
///
/// # Returns
///
/// A new repository instance with `result` initialized.
use crate::{
    Data::Result::ResultData,
    Interfaces::{ IData::IData, IDataRepository::IDataRepository, KindOfRepoType },
};
use serde::{ Deserialize, Serialize };
use serde_json::error;

#[repr(C)]
#[derive(Default, Serialize, Deserialize)]
pub struct ResultDataRepository {
    pub result: Option<Box<dyn IData>>,
}

#[typetag::serde]
impl IDataRepository for ResultDataRepository {
    fn getType(&self) -> KindOfRepoType {
        KindOfRepoType::RESULTREPO
    }

    fn to_json(&self, inner: bool) -> error::Result<String> {
        if inner { serde_json::to_string(&self.result) } else { serde_json::to_string(self) }
    }
}

impl ResultDataRepository {
    #[must_use]
    pub fn new(result: &str) -> Self {
        Self {
            result: Some(Box::new(ResultData::new(result))),
        }
    }
}
