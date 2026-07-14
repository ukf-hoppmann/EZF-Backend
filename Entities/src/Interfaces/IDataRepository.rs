/// Defines a thread-safe, serializable repository abstraction with runtime downcasting support.
///
/// Implementors of this trait represent concrete repository types that can be used behind
/// trait objects, identified by their [`KindOfRepoType`], and serialized through `typetag`.
///
/// This interface is intended for polymorphic repository handling where the concrete type may
/// need to be recovered at runtime.
///
/// # Serialization
/// The trait is annotated with `#[typetag::serde(tag = "repository")]`, enabling tagged
/// serialization and deserialization of trait objects.
///
/// # Thread Safety
/// Implementations must be safe to share and transfer across threads, as required by
/// [`Sync`] and [`Send`].
///
/// # Returns
/// A value describing the concrete kind of repository implementation.
///
/// # Returns
/// An [`error::Result`] containing the JSON representation of the repository.
///
/// # Parameters
/// * `inner` - Indicates whether nested or internal data should be included in the serialized output.
///
/// # Errors
/// Returns an error if the repository cannot be serialized to JSON.
use super::KindOfRepoType;
use downcast_rs::{ impl_downcast, DowncastSync };
use serde_json::error;

#[typetag::serde(tag = "repository")]
pub trait IDataRepository: Sync + Send + DowncastSync {
    fn getType(&self) -> KindOfRepoType;

    fn to_json(&self, inner: bool) -> error::Result<String>;
}

impl_downcast!(sync IDataRepository);
