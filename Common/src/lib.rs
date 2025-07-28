#![allow(non_snake_case)]

pub mod Database;
pub mod Helper;
pub mod Interfaces;
pub mod Logging;
pub mod Net;
pub mod User;

#[macro_use]
extern crate custom_derive;
#[macro_use]
extern crate enum_derive;

pub mod Templates {
    use rust_embed::RustEmbed;

    #[derive(RustEmbed)]
    #[folder = "templates/log/config/"]
    pub struct LogConfigAsset;

    pub const LOGTEMPLATE: &'static str = "log4rs.tmp";
}
