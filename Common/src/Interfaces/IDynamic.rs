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
