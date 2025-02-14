use std::path::PathBuf;

pub const PLUGIN_CONFIGFILE: &'static str = "config.json";

pub fn GetMainConfigPath() -> PathBuf {
    let mut path = std::env::current_dir()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    path.push("Config");

    path
}

pub fn GetPluginDatabaseConfigPath(name: &str) -> PathBuf {
    let mut path = std::env::current_dir()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    path.push("Plugins/Database");
    path.push(name);

    path
}
