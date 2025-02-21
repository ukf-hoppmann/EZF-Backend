#![allow(non_snake_case)]

use diesel::MysqlConnection;
use function_name::named;
use std::{
    any::Any,
    io::{Error, ErrorKind},
    path::PathBuf,
    sync::Arc,
};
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
    Operation::{self, KindOfOperation},
    Requests::{
        LoadDatabaseRequest::LoadDatabaseRequest, SaveDatabaseRequest::SaveDatabaseRequest,
    },
};

pub(crate) mod DataAccess;
pub(crate) mod InternalData;
pub(crate) mod LoadResponse;

#[repr(C)]
#[repr(align(1))]
#[derive(Default)]
pub struct Onkostar {
    loaded: bool,
    configfile: String,
    pub(crate) request: Option<Box<dyn IRequest>>,
    pub(crate) connector: Option<Arc<anyhow::Result<MysqlConnection, String>>>,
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

impl Clone for Onkostar {
    fn clone(&self) -> Self {
        let mut clonedRequest = None;
        if self.request.is_some() {
            clonedRequest = Some(self.request.as_ref().unwrap().to_box());
        }
        Self {
            loaded: self.loaded.clone(),
            configfile: self.configfile.clone(),
            request: clonedRequest,
            connector: self.connector.clone(),
        }
    }
}

impl IOperation for Onkostar {
    /*
     * This function is used to apply the domain
     */
    fn apply(&mut self) -> anyhow::Result<Box<dyn IResponse>> {
        self.to_src_box().apply()
    }

    /*
        This function get the data source interface
    */
    fn getDatasource(&mut self) -> Option<Box<dyn IDataSource>> {
        Some(self.to_src_box())
    }

    fn build(&mut self, op: Operation::KindOfOperation, protocol: &str) {
        match op {
            Operation::KindOfOperation::Load => {
                self.request = Some(LoadDatabaseRequest::Build(protocol).to_box());
            }
            Operation::KindOfOperation::Save => {
                self.request = Some(SaveDatabaseRequest::Build(protocol).to_box());
            }
            _ => unimplemented!(),
        }
    }

    /*
        This function get the operation interface
    */
    fn to_op_box(&self) -> Box<dyn IOperation> {
        let this = self.clone();
        Box::new(this)
    }
}

impl IDomain for Onkostar {
    /*
        This function get the operation interface
    */
    fn getOperation(&mut self) -> Option<Box<dyn IOperation>> {
        Some(self.to_op_box())
    }
}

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
        if !self.loaded {
            let result = Common::Helper::Functions::readfiletostring(&self.configfile);
            if let Ok(json) = result.as_ref() {
                let path = PathBuf::from(&self.configfile)
                    .parent()
                    .unwrap()
                    .to_string_lossy()
                    .to_string();
                let result = Common::Database::Sql::ConfigFactory::create(&path, json).is_ok();
                if result {
                    let connectionResult: Result<MysqlConnection, String> = establishConnector();
                    self.loaded = connectionResult.is_ok();
                    if self.loaded {
                        self.connector = Some(Arc::new(connectionResult));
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
        if self.loaded {
            if removeConnector().is_ok() {
                self.loaded = false;
            }
        }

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
                if self.loaded {
                    let connectorResult = Arc::clone(self.connector.as_ref().unwrap());
                    let connectorRef = connectorResult.as_ref().as_ref().unwrap()
                        as *const MysqlConnection
                        as *mut MysqlConnection;
                    if let Some(connector) = unsafe { connectorRef.as_mut() } {
                        let response =
                            LoadResponse::LoadResponse::build(connector, request.to_box());
                        return Ok(Box::new(response));
                    }
                    // let connectorResult = Arc::clone(self.connector.as_ref().unwrap());
                    // if let Ok(connectorMut) = Arc::try_unwrap(connectorResult).as_mut() {
                    //     if let Ok(connector) = connectorMut {
                    //         let response =
                    //             LoadResponse::LoadResponse::build(connector, request.to_box());
                    //         return Ok(Box::new(response));
                    //     }
                    // }
                } else {
                    return Err(Error::from(ErrorKind::NotConnected).into());
                }
            }
            _ => unimplemented!(),
        }

        Err(Error::from(ErrorKind::NotConnected).into())
    }

    /*
        This function is used to get the request
    */
    fn getRequest(&self) -> &dyn IRequest {
        let request = self.request.as_ref().unwrap();
        request.as_ref()
    }

    fn to_src_box(&self) -> Box<dyn IDataSource> {
        let this = self.clone();
        Box::new(this)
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
