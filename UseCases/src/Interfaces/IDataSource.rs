/*
    This trait is used to define the data source of the plugin
*/
pub trait IDataSource {
    /*
        This function applies the domain of the plugin
    */
    fn apply(&mut self) -> bool {
        false
    }
}
