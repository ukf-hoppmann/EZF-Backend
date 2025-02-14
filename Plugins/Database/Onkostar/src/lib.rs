#![allow(non_snake_case)]

use std::{
    any::Any,
    io::{Error, ErrorKind},
    path::PathBuf,
};

use diesel::MysqlConnection;
use function_name::named;
use Common::{
    Database::{
        Helper::GetPluginDatabaseConfigPath,
        Sql::ConnectionFactory::{establishConnector, removeConnector},
    },
    Interfaces::IDynamic::IDynamic,
};
use UseCases::{
    declare_plugin,
    Interfaces::{
        IDataSource::IDataSource, IDomain::IDomain, IOperation::IOperation, IPlugin::IPlugin,
        IRequest::IRequest, IResponse::IResponse,
    },
    Operation::KindOfOperation,
};

pub mod LoadResponse;

#[repr(C)]
#[repr(align(1))]
#[derive(Default)]
pub struct Onkostar {
    loaded: bool,
    configfile: String,
    pub(crate) request: Option<Box<dyn IRequest>>,
    pub(crate) connector: Option<anyhow::Result<MysqlConnection, String>>,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for Onkostar {}
unsafe impl Sync for Onkostar {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for Onkostar {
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

impl IDomain for Onkostar {}

/*
 * This implementation is used to implement the IPlugin trait
*/
impl IPlugin for Onkostar {
    /*
     * This function returns the name of the plugin
     */
    fn name(&self) -> &'static str {
        "Onkostar"
    }

    /*
     * This function is called when the plugin is loaded
     */
    fn on_load(&mut self) -> bool {
        if !self.loaded && self.connector.is_none() {
            let result = Common::Helper::Functions::readfiletostring(&self.configfile);
            if let Ok(json) = result.as_ref() {
                let path = PathBuf::from(&self.configfile)
                    .parent()
                    .unwrap()
                    .to_string_lossy()
                    .to_string();
                let result = Common::Database::Sql::ConfigFactory::create(&path, json).is_ok();
                if result {
                    let connectionResult = establishConnector();
                    self.loaded = connectionResult.is_ok();
                    if self.loaded {
                        self.connector = Some(connectionResult);
                    }
                }
            }
        }

        self.loaded
    }

    /*
     * This function is called when the plugin is unloaded
     */
    fn on_unload(&mut self) -> bool {
        if self.loaded && self.connector.is_some() {
            let result = removeConnector().is_ok();
            if result {
                self.connector = None;
            }
            self.loaded = false;
        }

        self.loaded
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
    fn domainSetup(&mut self, _operation: Box<dyn IOperation>) {}

    /*
     * This function returns the status of the plugin
     */
    fn isLoaded(&self) -> bool {
        self.loaded
    }
}

impl IDataSource for Onkostar {
    /*
        This function applies the domain of the plugin
    */
    #[named]
    fn apply(&mut self) -> anyhow::Result<Box<dyn IResponse>> {
        Common::Logging::Logger::Log::Dump(
            "{} invoked ...",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&("Onkostar::".to_string() + function_name!())],
        );

        let request = self.getRequest();
        let op = request.getOperation();
        match op {
            KindOfOperation::Load => {
                if self.connector.is_some() {
                    let response = LoadResponse::LoadResponse::build(
                        self.connector.as_ref().unwrap(),
                        request,
                    );
                    return Ok(Box::new(response));
                } else {
                    return Err(Error::from(ErrorKind::NotConnected).into());
                }
            }
            _ => unimplemented!(),
        }
    }

    /*
        This function is used to get the request
    */
    fn getRequest(&self) -> &dyn IRequest {
        let request = self.request.as_ref().unwrap();
        request.as_ref()
    }

    /*
        This function is used to set the request
    */
    fn setRequest(&mut self, request: Box<dyn IRequest>) {
        self.request = Some(request);
    }
}

impl Onkostar {
    pub(crate) fn new() -> Self {
        let mut this = Onkostar::default();
        let path = GetPluginDatabaseConfigPath(this.name());
        let absolute_path = path.join(Common::Database::Helper::PLUGIN_CONFIGFILE.to_string());
        this.configfile = absolute_path.to_str().unwrap().to_string();

        this
    }
}

/*
 * This function creates a new instance of the plugin
 */
pub fn CreatePlugin() -> Box<dyn IPlugin> {
    Entities::register_test_logger(Common::Logging::LogConstants::VALUE_DEF_LOGLEVEL);
    Box::new(Onkostar::new())
}

/*
 * This macro is used to declare the plugin
 */
declare_plugin!(CreatePlugin);
