/// Represents the configuration for different user groups within the system.
///
/// # Fields
/// - `ezf_users`: A mapping of EZF user keys to their corresponding string values.
/// - `onco_users`: A mapping of Onco user keys to their corresponding string values.
/// - `humgen_users`: A mapping of HumGen user keys to their corresponding string values.
///
/// Provides serialization and deserialization via Serde, and utility functions for
/// JSON conversion and mapped value lookup.
use crate::{ Data::ConfigMapper::MappingKey, Interfaces::{ IData::IData, KindOfDataType } };
use serde::{ Deserialize, Serialize };
use serde_json::{ error, Error };
use std::{ any::Any, collections::HashMap };
use uuid::Uuid;
use Common::{ Helper::{ vectorize, Functions::to_static_str }, Interfaces::IDynamic::IDynamic };

pub const ROLE_EZF: &'static str = "ROL-ACL-EZFINDINGS-EZFUser";
pub const ROLE_ONCO: &'static str = "ROL-ACL-EZFINDINGS-EZF-MV_Onco";
pub const ROLE_HUMGEN: &'static str = "ROL-ACL-EZFINDINGS-EZF-MV-HumGen";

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

    pub fn CreateUsernameListFromUserGroups(&self, user: &str) -> String {
        let workingUserParts = user.split(',').collect::<Vec<&str>>();
        let workingUserIdent = format!("{},{}", workingUserParts[0], workingUserParts[1]);
        let workingUserGroup = to_static_str(workingUserParts.last().unwrap().to_string());

        let searchMap;
        let mut alternateSearchMaps = Vec::default();

        match workingUserGroup {
            ROLE_ONCO => {
                searchMap = &self.onco_users;
                alternateSearchMaps.push(&self.humgen_users);
            }
            ROLE_HUMGEN => {
                searchMap = &self.humgen_users;
                alternateSearchMaps.push(&self.onco_users);
            }
            _ => todo!(),
        }

        let mut usernames = Vec::default();
        for item in searchMap.iter() {
            usernames.push(format!("{},{}", item.0.key.clone(), workingUserGroup));
            for alternate in &alternateSearchMaps {
                if
                    alternate
                        .iter()
                        .find(|s| s.0.key.eq(&workingUserIdent))
                        .is_some()
                {
                    for i in alternate.iter() {
                        usernames.push(format!("{},{}", i.0.key.clone(), i.1.clone()));
                    }
                }
            }
        }

        let elements = usernames
            .iter()
            .map(|x| format!("'{}'", x.to_string()))
            .collect::<Vec<_>>()
            .join(",");

        elements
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
    fn get_type(&self) -> KindOfDataType {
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
