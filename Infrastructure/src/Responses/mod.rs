/// A module containing various response types for the EZF Backend Infrastructure.
///
/// # Modules
///
/// - [`ErrorResponse`] - Public module for handling error responses.
/// - [`LoadDatabaseResponse`] - Module for handling database load responses.
/// - [`LoadFileResponse`] - Module for handling file load responses.
/// - [`SaveFileResponse`] - Module for handling file save responses.
///
/// # Functions
///
/// - [`fallback_repository`] - Creates a fallback repository when an error occurs.

/// Creates a fallback [`IDataRepository`] implementation using an [`ErrorRepository`].
///
/// This function is used as a fallback mechanism when a valid repository cannot be provided.
/// It wraps an [`ErrorRepository`] in a [`Box`] and returns it as a trait object.
///
/// # Arguments
///
/// * `message` - A string slice that holds the error message to be used by the [`ErrorRepository`].
///
/// # Returns
///
/// A [`Box`] containing a trait object implementing [`IDataRepository`], backed by an [`ErrorRepository`].
///
/// # Example
///
/// ```rust
/// let repository = fallback_repository("An error occurred while loading the database.");
/// ```
pub mod ErrorResponse;
pub(crate) mod LoadDatabaseResponse;
pub(crate) mod LoadFileResponse;
pub(crate) mod SaveFileResponse;

use Entities::{
    Interfaces::IDataRepository::IDataRepository,
    Repositories::ErrorRepository::ErrorRepository,
};

pub(crate) fn fallback_repository(message: &str) -> Box<dyn IDataRepository> {
    Box::new(ErrorRepository::new(message, None))
}
