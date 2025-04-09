use crate::Protocol::Builder::Protocol;

use super::IDomain::IDomain;

/*
 * This macro is used to declare the plugin
 */
#[macro_export]
macro_rules! declare_plugin {
    ($constructor:path) => {
        /*
         * This function is used to instantiate the plugin
         */
        #[no_mangle]
        pub fn Instantiate() -> Box<dyn IPlugin> {
            let constructor: fn() -> Box<dyn IPlugin> = $constructor;
            let plugin = constructor();
            plugin
        }
    };
}

/*
 * This trait represents the IPlugin trait
 */
pub trait IPlugin: /*IDynamic +*/ Send + Sync {
    /*
     * This function returns the status of the plugin
     */
    fn isLoaded(&self) -> bool {
        false
    }

    /*
     * This function returns the name of the plugin
     */
    fn name(&self) -> &'static str;

    /*
     * This function is called when the plugin is loaded
     */
    fn on_load(&mut self) -> bool;

    /*
     * This function is called when the plugin is unloaded
     */
    fn on_unload(&mut self) -> bool;

    /*
     * This function returns the domain of the plugin
     */
    fn getDomain(&mut self) -> &mut dyn IDomain;

    /*
     * This function is used to setup the domain
     */
    fn domainSetup(&mut self, path: Option<&str>, protocol: &Protocol);

    /*
     * This function returns the protocol of the plugin
     */
    fn buildProtocol(&mut self, _function: &str, _params: &str) -> Protocol { unimplemented!() }
    
}
