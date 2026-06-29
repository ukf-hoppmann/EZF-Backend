/// Represents the main configuration settings for the application.
///
/// # Fields
/// - `function_modules`: A mapping of function module keys to their string representations.
/// - `loglevel`: The logging level for the application.
/// - `apikey`: The API key used for authentication.
/// - `domain`: Optional domain name for the application.
/// - `secureCookie`: Indicates if cookies should be marked as secure.
/// - `httpOnlyCookie`: Indicates if cookies should be marked as HTTP only.
/// - `cookieExpireSeconds`: The expiration time for cookies in seconds.
/// - `baseUrlExtension`: Optional base URL extension.
/// - `oisecretkeys`: Secret keys for OpenID integration.
/// - `oisidkey`: Session ID key for OpenID.
/// - `oiuserkeys`: User keys for OpenID.
/// - `oiusergroupkeys`: User group keys for OpenID.
/// - `oiaudienceid`: Audience ID for OpenID.
/// - `oiredirectendpoint`: Redirect endpoint for OpenID.
/// - `authorize`: Authorization endpoint.
/// - `redirectafterlogin`: URL to redirect to after login.
/// - `oilogoutaddr`: Logout address for OpenID.
/// - `oiloginaddr`: Login address for OpenID.
/// - `oiconfiguration`: Configuration string for OpenID.
/// - `systemuser`: System user identifier.
///
/// # Methods
/// - `to_json`: Serializes the configuration to a JSON string.
/// - `findMappedValue`: Finds a mapped value in the provided search map based on the input value.
use crate::Data::ConfigMapper::{ find_keys_for_value, MappingKey };
use crate::Interfaces::{ IData::IData, KindOfDataType };
use serde::{ Deserialize, Serialize };
use serde_json::{ error, Error };
use std::{ any::Any, collections::HashMap };
use uuid::Uuid;
use Common::Helper::vectorize;
use Common::Helper::Functions::to_static_str;
use Common::Interfaces::IDynamic::IDynamic;

#[repr(C)]
#[derive(Default, Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct MainConfig {
    #[serde(with = "vectorize")]
    pub function_modules: HashMap<MappingKey, String>,
    pub allowedOrigins: Vec<String>,
    pub servicelocation: String,
    pub deploymentlocation: String,
    pub loglevel: String,
    pub apikey: String,
    pub domain: Option<String>,
    pub secureCookie: bool,
    pub httpOnlyCookie: bool,
    pub cookieExpireSeconds: i64,
    pub baseUrlExtension: Option<String>,
    pub oisidkey: String,
    pub oisecretkeys: String,
    pub oiuserkeys: String,
    pub oiusergroupkeys: String,
    pub oildapconfigurationendpoint: String,
    pub oikeycloakbase: String,
    pub oirealm: String,
    pub oiclientid: String,
    pub oiclientsecret: String,
    pub oiredirectendpoint: String,
    pub oilogoutendpoint: String,
    pub oiauthendpoint: String,
    pub oikeycloaktokenendpoint: String,
    pub oildaptokenendpoint: String,
    pub loginurl: String,
    pub redirectafterlogin: String,
    pub loginauthorizedclient: String,
    pub systemuser: String,
}

impl MainConfig {
    /// Function that get
    ///
    /// # Return
    ///
    /// * `ConfigBuilder`
    pub fn to_json(&self) -> Result<String, Error> {
        let result = serde_json::to_string(self);
        result
    }

    pub fn findMappedValue(
        &self,
        inputvalue: &str,
        searchmap: &HashMap<MappingKey, String>
    ) -> Option<&'static str> {
        let foundkeys = find_keys_for_value(
            &self.function_modules,
            inputvalue.to_lowercase().as_str()
        );

        let indexOption = foundkeys
            .iter()
            .enumerate()
            .find(|&key| searchmap.contains_key(key.1));

        if let Some(index) = indexOption {
            let value: String = searchmap[index.1].to_owned().into();
            return Some(to_static_str(value));
        }

        None
    }
}

/*
    This struct is used to store the core information of a patient.
    It will be used to identy a patient and to store the basic information of a patient.
    Genetic data will be linked but stored in a different struct.
*/
#[repr(C)]
#[derive(Debug, Default, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct ConfigCore {
    #[serde(skip)]
    pub id: Uuid,
    pub mainConfig: MainConfig,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for ConfigCore {}
unsafe impl Sync for ConfigCore {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for ConfigCore {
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

#[typetag::serde]
impl IData for ConfigCore {
    fn get_type(&self) -> KindOfDataType {
        KindOfDataType::ConfigCore
    }

    fn to_box(&self) -> Box<dyn IData> {
        Box::new(self.clone())
    }

    fn to_json(&self) -> error::Result<String> {
        let result = serde_json::to_string(&self)?;
        Ok(result)
    }
}
