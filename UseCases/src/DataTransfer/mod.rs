//! Application boundary for dataset import/export operations.
//!
//! The application layer exposes a transport-neutral contract. Concrete plugin-host dispatch
//! remains an infrastructure concern and is injected through [`DatasetTransferPort`].

pub mod Application;
