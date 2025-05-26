/// The `Any` trait is implemented by all types, and can be used for dynamic typing.
///
/// It enables dynamic downcasting of trait objects to concrete types at runtime.
/// This is particularly useful for cases where the concrete type of a value is not known until runtime.
///
/// # Examples
///
/// ```
/// use std::any::Any;
///
/// fn print_if_string(value: &dyn Any) {
///     if let Some(string) = value.downcast_ref::<String>() {
///         println!("String value: {}", string);
///     } else {
///         println!("Not a String.");
///     }
/// }
/// ```
///
/// # See also
/// - [`std::any::TypeId`]: For obtaining a unique identifier for a type.
/// - [`Any::downcast_ref`], [`Any::downcast_mut`]: For attempting to downcast to a concrete type.
///
/// # Safety
/// Downcasting is only safe if the type matches the expected type.
use std::any::Any;

/*
 * This trait represents the IDynamic trait
 */
pub trait IDynamic {
    /*
     * This function returns the plugin as any
     */
    fn as_any(&self) -> &dyn Any;

    /*
     * This function returns the plugin as mutable any
     */
    fn as_any_mut(&mut self) -> &mut dyn Any;

    /*
     * This function is used to convert the plugin to any
     */
    fn convert(&self) -> &dyn Any {
        self.as_any()
    }

    /*
     * This function is used to convert the plugin to mutable any
     */
    fn convert_mut(&mut self) -> &mut dyn Any {
        self.as_any_mut()
    }
}
