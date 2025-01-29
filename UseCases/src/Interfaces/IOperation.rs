/*
    This trait is used to define the operations that the plugin will have
*/
pub trait IOperation {
    /*
        This function applies the domain of the plugin
    */
    fn apply(&mut self) -> bool {
        false
    }
}
