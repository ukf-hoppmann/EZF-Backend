/// Represents the primary runtime/application configuration.
///
/// This type contains authentication/identity provider settings, cookie/security flags,
/// service/deployment metadata, allowed origins, and authorization list mappings.
///
/// # Serialization
/// - Serializable/deserializable via `serde`.
/// - `authorization_lists` uses a custom `vectorize` serde adapter.
///
/// # Notes
/// - Field names are intentionally aligned with existing external configuration keys.
/// - Optional values are represented with `Option<String>`.
///
/// # Methods
/// - `to_json`: Serializes the full `MainConfig` instance into a JSON string.
use crate::Data::ConfigMapper::MappingKey;
use crate::Interfaces::{ IData::IData, KindOfDataType };
use Common::Helper::vectorize;
use Common::Interfaces::IDynamic::IDynamic;
use serde::{ Deserialize, Serialize };
use serde_json::{ error, Error };
use std::{ any::Any, collections::HashMap };
use uuid::Uuid;

#[repr(C)]
#[derive(Default, Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct MainConfig {
    #[serde(with = "vectorize")]
    pub authorization_lists: HashMap<MappingKey, String>,
    pub allowedOrigins: Vec<String>,
    pub servicelocation: String,
    pub deploymentlocation: String,
    pub loglevel: String,
    pub domain: Option<String>,
    pub secureCookie: bool,
    pub httpOnlyCookie: bool,
    pub cookieExpireSeconds: i64,
    pub baseUrlExtension: Option<String>,
    pub preferredidp: Option<String>,
    pub oiidentitysource: String,
    pub oiallowinsecuretls: bool,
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
    pub oiuserinfo: String,
    pub oilogoutendpoint: String,
    pub oiauthendpoint: String,
    pub oikeycloaktokenendpoint: String,
    pub oildaptokenendpoint: String,
    pub loginurl: String,
    pub redirectafterlogin: String,
    pub systemuser: String,
}

impl MainConfig {
    pub fn to_json(&self) -> Result<String, Error> {
        serde_json::to_string(self)
    }
}

#[repr(C)]
#[derive(Debug, Default, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct ConfigCore {
    #[serde(skip)]
    pub id: Uuid,
    pub mainConfig: MainConfig,
}

impl IDynamic for ConfigCore {
    fn as_any(&self) -> &dyn Any {
        self
    }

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
        serde_json::to_string(self)
    }
}
