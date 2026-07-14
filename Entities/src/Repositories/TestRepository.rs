/// A minimal test implementation of [`IDataRepository`].
///
/// `TestRepository` is a serializable/deserializable repository type used for
/// connectivity or wiring checks rather than actual data access.
///
/// # Behavior
/// - [`IDataRepository::getType`] always returns [`KindOfRepoType::TESTREPO`].
/// - [`IDataRepository::to_json`] returns a fixed success message:
///   `"Database connected but no data read!"`.
///
/// # Notes
/// This type contains no fields and is intended as a lightweight placeholder
/// repository for testing or fallback scenarios.
use crate::Interfaces::{ IDataRepository::IDataRepository, KindOfRepoType };
use serde::{ Deserialize, Serialize };
use serde_json::error;

#[repr(C)]
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct TestRepository {}

#[typetag::serde]
impl IDataRepository for TestRepository {
    fn getType(&self) -> KindOfRepoType {
        KindOfRepoType::TESTREPO
    }

    fn to_json(&self, _inner: bool) -> error::Result<String> {
        Ok("Database connected but no data read!".to_owned())
    }
}
