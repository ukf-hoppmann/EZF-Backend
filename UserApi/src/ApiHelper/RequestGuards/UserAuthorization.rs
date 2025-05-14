pub(crate) mod UserAuthorization {
    use crate::ApiHelper::RequestGuards::Urls::OIUrlType;
    use base64::{engine::general_purpose, Engine};
    use dyn_fmt::AsStrFormatExt;
    use rand::Rng;
    use reqwest::Url;
    use std::str::FromStr;
    use Infrastructure::{
        BuildOperationHandler,
        Datasource::{KindOfDatabase, WriteToDBType},
        MainSetup::MainConfigFactory,
    };
    use UseCases::Interfaces::IResponse::IResponse;

    pub(crate) fn loginurl() -> Url {
        let url = getUrl(&OIUrlType::LoginUrl.to_string()).unwrap();
        Url::from_str(&url).unwrap()
    }

    pub(crate) fn logouturl() -> Url {
        let url = getUrl(&OIUrlType::LogoutUrl.to_string()).unwrap();
        Url::from_str(&url).unwrap()
    }

    pub(crate) fn processPersistUser(
        userAsJson: &str,
    ) -> anyhow::Result<Box<dyn IResponse>, String> {
        let protocol = UseCases::GeneralFunctionFactory::CreateProtocol(
            &UseCases::Protocol::GeneralFuncton::SetUserToDatabase.to_string(),
            &format!(
                "{}|{}",
                KindOfDatabase::MolgenDB.to_string(),
                format!(
                    "{}:{}:{}",
                    general_purpose::STANDARD.encode(userAsJson),
                    WriteToDBType::InsertUser.to_string(),
                    WriteToDBType::UpdateUser.to_string(),
                )
            ),
        );

        let responseResult = UseCases::ApplyPatientManager(None, &protocol, BuildOperationHandler);
        let response = match responseResult {
            Ok(response) => response,
            Err(_) => {
                return Err(format!(
                    "Database -> {}",
                    responseResult.err().unwrap().to_string()
                ));
            }
        };

        if let Ok(json) = response.getRepository().to_json(true) {
            let conversion = serde_json::from_str::<Entities::Data::Result::ResultData>(&json);
            if conversion.is_err() {
                let conversion = serde_json::from_str::<Entities::Data::Error::ErrorData>(&json);
                if conversion.is_ok() {
                    return Err(format!("Database -> {}", conversion.unwrap().error));
                }
            }
        }

        Ok(response)
    }
    // pub(crate) fn to_value(jwtToken: &TokenData<HashMap<String, Value>>) -> Value {
    //     let mut jwtResult = JWT::default();
    //     for item in jwtToken.claims.iter() {
    //         jwtResult.claims.insert(item.0.clone(), item.1.clone());
    //     }

    //     if !jwtResult.claims.is_empty() {
    //         return serde_json::to_value(jwtResult.claims).unwrap();
    //     }

    //     Value::Null
    // }

    fn getUrl(urlType: &str) -> Option<String> {
        let test = urlType.parse::<OIUrlType>();
        if let Ok(query) = test {
            match query {
                OIUrlType::LoginUrl => {
                    let mainConfig = MainConfigFactory::getConfig();

                    let mut rng = rand::rng();
                    let nonce = rng.random_range(10000000..99999999).to_string();

                    let url = mainConfig.oiloginaddr.format(&[
                        mainConfig.oiaudienceid,
                        mainConfig.oiredirectendpoint,
                        nonce,
                    ]);
                    return Some(url);
                }
                OIUrlType::LogoutUrl => {
                    let mainConfig = MainConfigFactory::getConfig();
                    return Some(mainConfig.oilogoutaddr);
                }
            }
        }

        None
    }
}
