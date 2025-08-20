/// Creates and configures user group mappings based on JWT claims and provided user group keys.
///
/// This function parses the provided JWT claims and user group keys to determine the user's group membership.
/// It then updates the user group configuration accordingly, simulating user roles if `__SIMULATEUSER__` is enabled.
/// The function supports roles such as `ROLE_EZF`, `ROLE_ONCO`, and `ROLE_HUMGEN`, and inserts the user into the
/// appropriate group mapping. After updating, it triggers a rebuild of the user group configuration.
///
/// # Arguments
///
/// * `jwt` - A reference to the JWT token data containing user claims.
/// * `usergroupkeys` - A semicolon-separated string of user group keys to check against the JWT claims.
/// * `userIdent` - A comma-separated string identifying the user.
///
/// # Returns
///
/// Returns `true` if the user group configuration was successfully updated and rebuilt, otherwise `false`.
///
/// # Panics
///
/// Panics if the expected claim or user identifier format is not present.
///
/// # Example
///
/// ```rust
/// let success = CreateUserGroupConfiguration(&jwt, "key;groupname1;groupname2", "user_id,other_info");
/// ```
pub(crate) mod UserGroupAuthentication {
    use std::collections::HashMap;

    use jsonwebtoken::TokenData;
    use serde_json::Value;
    use Common::Helper::Functions::to_static_str;
    use Entities::Data::{
        ConfigMapper::MappingKey,
        UserGroupsConfigCore::{ROLE_EZF, ROLE_HUMGEN, ROLE_ONCO},
    };
    use Infrastructure::MainSetup::ConfigUsergroupFactory;

    pub(crate) fn CreateUserGroupConfiguration(
        jwt: &TokenData<HashMap<String, Value>>,
        usergroupkeys: &str,
        userIdent: &str,
        simulatedUsergroup: Option<&String>,
    ) -> bool {
        let mut result = false;
        let keys = usergroupkeys.split(';').collect::<Vec<&str>>();
        let claim = *keys.first().unwrap();
        if jwt.claims[claim].is_array() {
            let parts = userIdent.split(',').collect::<Vec<&str>>();
            let ref ident = format!("{},{}", parts[0], parts[1]);

            let arr = jwt.claims[claim].as_array().unwrap();
            let mut usergroups = ConfigUsergroupFactory::getConfigUserGroups();
            for i in 1..keys.len() {
                let found = arr.iter().enumerate().find(|s| {
                    s.1.as_str()
                        .unwrap()
                        .to_lowercase()
                        .eq(&keys[i].to_lowercase())
                });

                if found.is_some() {
                    let mut foundGroup =
                        to_static_str(found.unwrap().1.as_str().unwrap().to_string());
                    if simulatedUsergroup.is_some() {
                        foundGroup = to_static_str(simulatedUsergroup.unwrap().clone());
                    }

                    match foundGroup {
                        ROLE_EZF | ROLE_ONCO => {
                            result = true;
                            usergroups.onco_users.insert(
                                MappingKey {
                                    key: ident.to_string(),
                                },
                                ROLE_ONCO.to_string(),
                            );
                        }
                        ROLE_HUMGEN => {
                            result = true;
                            if simulatedUsergroup.is_some() {
                                usergroups.humgen_users.insert(
                                    MappingKey {
                                        key: ident.to_string(),
                                    },
                                    simulatedUsergroup.unwrap().clone(),
                                );
                            } else {
                                usergroups.humgen_users.insert(
                                    MappingKey {
                                        key: ident.to_string(),
                                    },
                                    foundGroup.to_string(),
                                );
                            }
                        }
                        _ => todo!(),
                    }
                }
            }

            result = result && ConfigUsergroupFactory::rebuildUserGroups(&usergroups, true);
        }

        result
    }
}
