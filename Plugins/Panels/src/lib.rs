#![allow(non_snake_case)]

/// Imports the `named` attribute macro from the `function_name` crate.
///
/// The `named` macro can be used to annotate functions, allowing access to the function's name
/// at runtime via the `function_name!()` macro. This is useful for logging, debugging, or
/// tracing purposes where knowing the current function's name is beneficial.
///
/// # Example
/// ```rust
/// use function_name::named;
///
/// #[named]
/// fn example() {
///     println!("Function name: {}", function_name!());
/// }
/// ```
use function_name::named;
use std::{ any::Any, io::{ Error, ErrorKind } };
use Common::Interfaces::IDynamic::IDynamic;
use Infrastructure::{ BuildOperationHandler, MainSetup::prepareStartup };
use UseCases::{
    declare_plugin,
    Interfaces::{
        IDomain::IDomain,
        IOperation::IOperation,
        IPlugin::IPlugin,
        IResponse::IResponse,
    },
    Plugin::ApiContract::{ PluginKind, PluginManifest },
    Protocol::Builder::Protocol,
};

/*
 * This struct represents the plugin
 */
#[repr(C)]
#[repr(align(1))]
#[derive(Default)]
pub(crate) struct Panels {
    /*
     * This field represents the status of the plugin
     */
    loaded: bool,
    pub(crate) operation: Option<Box<dyn IOperation>>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for Panels {}
unsafe impl Sync for Panels {}

impl Clone for Panels {
    fn clone(&self) -> Self {
        let mut clonedOperation = None;
        if self.operation.is_some() {
            clonedOperation = Some(self.operation.as_ref().unwrap().to_op_box());
        }

        Self {
            loaded: self.loaded,
            operation: clonedOperation,
        }
    }
}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for Panels {
    /*
     * This function returns the plugin as any
     */
    fn as_any(&self) -> &dyn Any {
        self
    }

    /*
     * This function returns the plugin as mutable any
     */
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/*
 * This implementation is used to implement the IPlugin trait
 */
impl IPlugin for Panels {
    /*
     * This function returns the plugin as a boxed trait object
     */
    fn to_box(&self) -> Box<dyn IPlugin> {
        Box::new(self.clone())
    }

    /*
     * This function returns the name of the plugin
     */
    fn name(&self) -> String {
        "Panels".to_string()
    }

    fn manifest(&self) -> PluginManifest {
        PluginManifest::new(self.name(), env!("CARGO_PKG_VERSION"), PluginKind::Domain)
    }

    /*
     * This function is called when the plugin is loaded
     */
    fn on_load(&mut self) -> bool {
        self.loaded = prepareStartup().is_ok();
        self.loaded
    }

    /*
     * This function is called when the plugin is unloaded
     */
    fn on_unload(&mut self) -> bool {
        self.loaded = false;
        !self.loaded
    }

    /*
     * This function returns the domain of the plugin
     */
    fn getDomain(&mut self) -> &mut dyn IDomain {
        self
    }

    /*
     * This function is used to setup the domain
     */
    fn domainSetup(&mut self, path: Option<&str>, protocol: &Protocol) {
        self.operation = Some(BuildOperationHandler(path, protocol));
    }

    /*
     * This function returns the status of the plugins
     */
    fn isLoaded(&self) -> bool {
        self.loaded
    }
}

/*
 * This implementation is used to implement the IDomain trait
 */
impl IDomain for Panels {
    /*
     * This function is used to apply the domain of the plugin
     */
    #[named]
    fn apply(&mut self, user: &str) -> anyhow::Result<Box<dyn IResponse>> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("Panels::".to_string() + function_name!())]
        );

        if self.operation.is_some() {
            return self.operation.as_mut().unwrap().apply(user);
        }

        Err(Error::from(ErrorKind::Other).into())
    }

    /*
        This function get the operation interface
    */
    fn getOperation(&mut self) -> Option<Box<dyn IOperation>> {
        if let Some(operation) = self.operation.as_ref() {
            return Some(operation.to_op_box());
        }

        None
    }
}

/*
 * This implementation is used to implement the Panels struct
 */
impl Panels {
    /*
     * This function is used to setup the plugin
     */
    pub(crate) fn new() -> Self {
        Self::default()
    }

    // /*
    //  * This function is used to setup the domain
    //  */
    // fn domainSetup(&mut self) {
    //     // TODO setup internals here ...
    //     self.operation = None
    // }
}

/*
 * This function creates a new instance of the plugin
 */
pub fn CreatePlugin() -> Box<dyn IPlugin> {
    Box::new(Panels::new())
}

/*
 * This macro is used to declare the plugin
 */
declare_plugin!(CreatePlugin);
