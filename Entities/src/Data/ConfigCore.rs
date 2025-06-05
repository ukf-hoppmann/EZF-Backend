/// Imports the `IData` trait from the `Interfaces::IData` module and the `KindOfDataType` enum or type from the `Interfaces` module.
/// These imports are used for handling data interfaces and specifying the kind of data type within the configuration core.
use crate::Interfaces::{IData::IData, KindOfDataType};
use serde::{Deserialize, Serialize};
use serde_json::{error, Error};
use std::{any::Any, collections::HashMap};
use uuid::Uuid;
use Common::Helper::vectorize;
use Common::Helper::Functions::to_static_str;
use Common::Interfaces::IDynamic::IDynamic;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MappingKey {
    pub key: String,
}

#[repr(C)]
#[derive(Default, Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct MainConfig {
    #[serde(with = "vectorize")]
    pub function_modules: HashMap<MappingKey, String>,
    pub loglevel: String,
    pub apikey: String,
    pub domain: Option<String>,
    pub secureCookie: bool,
    pub httpOnlyCookie: bool,
    pub cookieExpireSeconds: i64,
    pub baseUrlExtension: Option<String>,
    pub oisecretkeys: String,
    pub oisidkey: String,
    pub oiuserkeys: String,
    pub oiusergroupkeys: String,
    pub oiaudienceid: String,
    pub oiredirectendpoint: String,
    pub authorize: String,
    pub redirectafterlogin: String,
    pub oilogoutaddr: String,
    pub oiloginaddr: String,
    pub oiconfiguration: String,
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

    pub fn findKeyfromMapping(
        &self,
        value: &str,
        searchmap: &HashMap<MappingKey, String>,
    ) -> Option<&'static str> {
        let indexOption = searchmap
            .iter()
            .enumerate()
            .find(|&r| r.1 .1.eq(value.to_lowercase().as_str()));

        if let Some(index) = indexOption {
            let key = index.1 .0.key.clone();
            return Some(to_static_str(key));
        }

        None
    }

    pub fn findValue(
        &self,
        functionname: &str,
        searchmap: &HashMap<MappingKey, String>,
    ) -> Option<&'static str> {
        let result = searchmap.iter().find_map(|(key, val)| {
            if key.key.eq(functionname) {
                Some(to_static_str(val.clone()))
            } else {
                None
            }
        });

        result
    }

    pub fn findMappedValue(
        &self,
        inputvalue: &str,
        searchmap: &HashMap<MappingKey, String>,
    ) -> Option<&'static str> {
        let foundkeys = MainConfig::find_keys_for_value(
            &self.function_modules,
            inputvalue.to_lowercase().as_str(),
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

    fn find_keys_for_value<'a>(
        map: &'a HashMap<MappingKey, String>,
        value: &str,
    ) -> Vec<&'a MappingKey> {
        map.iter()
            .filter_map(|(key, val)| {
                if val.to_lowercase().eq(value.to_lowercase().as_str()) {
                    Some(key)
                } else {
                    None
                }
            })
            .collect()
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
    fn getType(&self) -> KindOfDataType {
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
