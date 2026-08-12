/// Core configuration module for the EZF-Backend system.
///
/// This module provides the primary configuration structures used to manage
/// application settings, authentication, and deployment parameters.
///
/// # Structures
///
/// ## [`MainConfig`]
/// The main configuration struct holding all runtime settings for the application.
///
/// ### Fields
/// - `function_modules` - A serialized HashMap mapping [`MappingKey`] to module strings,
///   defining available functional modules.
/// - `allowedOrigins` - List of allowed CORS origins.
/// - `servicelocation` - The location identifier of the service.
/// - `deploymentlocation` - The deployment environment location.
/// - `loglevel` - The logging verbosity level.
/// - `domain` - Optional domain name for cookie and routing configuration.
/// - `secureCookie` - Whether cookies should be marked as secure.
/// - `httpOnlyCookie` - Whether cookies should be marked as HTTP-only.
/// - `cookieExpireSeconds` - Cookie expiration duration in seconds.
/// - `baseUrlExtension` - Optional base URL path extension.
/// - `oisidkey` - OpenID session ID key.
/// - `oisecretkeys` - OpenID secret keys.
/// - `oiuserkeys` - OpenID user keys.
/// - `oiusergroupkeys` - OpenID user group keys.
/// - `oildapconfigurationendpoint` - LDAP configuration endpoint URL.
/// - `oikeycloakbase` - Keycloak base URL.
/// - `oirealm` - Keycloak realm identifier.
/// - `oiclientid` - OpenID client ID.
/// - `oiclientsecret` - OpenID client secret.
/// - `oiredirectendpoint` - OAuth2 redirect endpoint URL.
/// - `oilogoutendpoint` - Logout endpoint URL.
/// - `oiauthendpoint` - Authorization endpoint URL.
/// - `oikeycloaktokenendpoint` - Keycloak token endpoint URL.
/// - `oildaptokenendpoint` - LDAP token endpoint URL.
/// - `loginurl` - URL for the login page.
/// - `redirectafterlogin` - URL to redirect to after successful login.
/// - `systemuser` - The system user identifier.
///
/// ## [`ConfigCore`]
/// A wrapper struct implementing [`IData`] and [`IDynamic`] for the [`MainConfig`],
/// providing integration with the application's data and dynamic dispatch systems.
///
/// ### Fields
/// - `id` - A [`Uuid`] uniquely identifying this configuration instance (skipped during serialization).
/// - `mainConfig` - The wrapped [`MainConfig`] instance.
///
/// # Implementations
///
/// ## `MainConfig`
/// - `to_json` - Serializes the configuration to a JSON string.
/// - `find_mapped_value` - Looks up a mapped value in a provided search map without memory allocation.
/// - `findMappedValue` - Backwards-compatible wrapper returning a `'static` string slice.
///   Prefer [`MainConfig::find_mapped_value`] in new code.
///
/// ## `ConfigCore`
/// Implements [`IDynamic`] for dynamic dispatch via `as_any` and `as_any_mut`,
/// and [`IData`] providing type identification, boxing, and JSON serialization.
use crate::Data::ConfigMapper::{ find_keys_for_value, MappingKey };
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
    pub function_modules: HashMap<MappingKey, String>,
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

    pub fn find_mapped_value<'a>(
        &self,
        inputvalue: &str,
        searchmap: &'a HashMap<MappingKey, String>
    ) -> Option<&'a str> {
        find_keys_for_value(&self.function_modules, inputvalue)
            .into_iter()
            .find_map(|key| searchmap.get(key).map(String::as_str))
    }

    pub fn findMappedValue(
        &self,
        inputvalue: &str,
        searchmap: &HashMap<MappingKey, String>
    ) -> Option<String> {
        self.find_mapped_value(inputvalue, searchmap).map(|value| value.to_owned())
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
