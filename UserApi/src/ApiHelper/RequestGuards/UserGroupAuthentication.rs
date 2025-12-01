/// Creates and updates user group configuration based on JWT claims, user group keys, user identity,
/// and an optional simulated user group.
///
/// This function checks if the user belongs to any of the specified user groups by inspecting the JWT claims.
/// If a match is found, it updates the corresponding user group configuration (e.g., `onco_users` or `humgen_users`)
/// with the user's identity and group role. If a simulated user group is provided, it overrides the detected group.
/// After updating, it triggers a rebuild of the user group configuration.
///
/// # Arguments
///
/// * `jwt` - Reference to the JWT token data containing user claims.
/// * `usergroupkeys` - Semicolon-separated string of user group keys to check against.
/// * `userIdent` - Comma-separated string representing the user's identity.
/// * `simulatedUsergroup` - Optional simulated user group to override the detected group.
///
/// # Returns
///
/// * `bool` - Returns `true` if the user group configuration was successfully updated and rebuilt, otherwise `false`.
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
                    result = true;
                    let mut foundGroup =
                        to_static_str(found.unwrap().1.as_str().unwrap().to_string());
                    if simulatedUsergroup.is_some() {
                        foundGroup = to_static_str(simulatedUsergroup.unwrap().clone());
                    }

                    match foundGroup {
                        ROLE_EZF | ROLE_ONCO => {
                            usergroups.onco_users.insert(
                                MappingKey {
                                    key: ident.to_string(),
                                },
                                ROLE_ONCO.to_string(),
                            );
                        }
                        ROLE_HUMGEN => {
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
