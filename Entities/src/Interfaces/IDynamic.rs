//! Runtime type-erasure support for entity values.
//!
//! `IDynamic` belongs to the domain/entity layer because it is only used by
//! entity types for downcasting. Keeping the trait here avoids coupling
//! `Entities` to infrastructure-oriented `Common` services.
use std::any::Any;

/// Provides runtime access to the concrete entity type.
pub trait IDynamic {
    /// Returns this value as [`Any`] for immutable downcasting.
    fn as_any(&self) -> &dyn Any;

    /// Returns this value as [`Any`] for mutable downcasting.
    fn as_any_mut(&mut self) -> &mut dyn Any;

    /// Convenience alias for [`Self::as_any`].
    fn convert(&self) -> &dyn Any {
        self.as_any()
    }

    /// Convenience alias for [`Self::as_any_mut`].
    fn convert_mut(&mut self) -> &mut dyn Any {
        self.as_any_mut()
    }
}
