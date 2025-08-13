/// Represents the configuration for different user groups within the system.
///
/// # Fields
/// - `ezf_users`: A mapping of EZF user keys to their corresponding string values.
/// - `onco_users`: A mapping of Onco user keys to their corresponding string values.
/// - `humgen_users`: A mapping of HumGen user keys to their corresponding string values.
///
/// Provides serialization and deserialization via Serde, and utility functions for
/// JSON conversion and mapped value lookup.
use crate::{
    Data::ConfigMapper::{find_keys_for_value, MappingKey},
    Interfaces::{IData::IData, KindOfDataType},
};
use serde::{Deserialize, Serialize};
use serde_json::{error, Error};
use std::{any::Any, collections::HashMap};
use uuid::Uuid;
use Common::{
    Helper::{vectorize, Functions::to_static_str},
    Interfaces::IDynamic::IDynamic,
};

#[repr(C)]
#[derive(Default, Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct UserGroupsConfig {
    #[serde(with = "vectorize")]
    pub onco_users: HashMap<MappingKey, String>,
    #[serde(with = "vectorize")]
    pub humgen_users: HashMap<MappingKey, String>,
}

impl UserGroupsConfig {
    /// Function that get
    ///
    /// # Return
    ///
    /// * `ConfigBuilder`
    pub fn to_json(&self) -> Result<String, Error> {
        let result = serde_json::to_string(self);
        result
    }

    pub fn CreateUsernameListFromUserGroups(&self, workingUser: &str) -> String {
        let workingUserParts = workingUser.split(',').collect::<Vec<&str>>();
        let workingUserGroup = to_static_str(workingUserParts.last().unwrap().to_string());

        let searchMap;

        match workingUserGroup {
            "ROL-ACL-EZFINDINGS-EZF-MV_Onco" => {
                searchMap = &self.onco_users;
            }
            "ROL-ACL-EZFINDINGS-EZF-MV-HumGen" => {
                searchMap = &self.humgen_users;
            }
            _ => todo!(),
        }

        let mut usernames = Vec::default();
        for item in searchMap.iter() {
            usernames.push(format!("{},{}", item.0.key.clone(), workingUserGroup));
        }

        let elements = usernames
            .iter()
            .map(|x| format!("'{}'", x.to_string()))
            .collect::<Vec<_>>()
            .join(",");

        elements
    }

    pub fn findMappedValue(
        &self,
        inputvalue: &str,
        searchmap: &HashMap<MappingKey, String>,
    ) -> Option<&'static str> {
        let mut foundkeys = Vec::default();
        let mut oncouserkeys =
            find_keys_for_value(&self.onco_users, inputvalue.to_lowercase().as_str());
        foundkeys.append(oncouserkeys.as_mut());
        let mut humgenuserkeys =
            find_keys_for_value(&self.humgen_users, inputvalue.to_lowercase().as_str());
        foundkeys.append(humgenuserkeys.as_mut());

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

#[repr(C)]
#[derive(Default, Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct UserGroupsConfigCore {
    #[serde(skip)]
    pub id: Uuid,
    pub userGroupsConfig: UserGroupsConfig,
}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for UserGroupsConfigCore {}
unsafe impl Sync for UserGroupsConfigCore {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for UserGroupsConfigCore {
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
impl IData for UserGroupsConfigCore {
    fn getType(&self) -> KindOfDataType {
        KindOfDataType::UserGroupsConfigCore
    }

    fn to_box(&self) -> Box<dyn IData> {
        Box::new(self.clone())
    }

    fn to_json(&self) -> error::Result<String> {
        let result = serde_json::to_string(&self)?;
        Ok(result)
    }
}
