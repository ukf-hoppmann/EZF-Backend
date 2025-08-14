pub(crate) mod ApiKey;
pub(crate) mod JWToken;
pub(crate) mod JwTokenManager;
pub(crate) mod Redirector;
pub(crate) mod UserAuthorization;
pub(crate) mod UserGroupAuthentication;

pub(crate) mod Urls {
    custom_derive! {
        #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
        pub enum OIUrlType {
            #[default]
            LoginUrl = 0x1,
            LogoutUrl = 0x2,
        }
    }

    custom_derive! {
        #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
        pub enum ApiUrlFunctionCaller {
            #[default]
            VERSION = 0x1,
         }
    }
}
