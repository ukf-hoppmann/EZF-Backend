//! Build script for the MolgenDB database plugin.

use std::env;
use std::collections::HashMap;

fn main() {
    let dockerized =
        env
            ::var("EZFBACKEND_DOCKERIZED")
            .ok()
            .and_then(|value| value.parse::<i32>().ok())
            .unwrap_or_default() == 1;

    let mut vars = HashMap::new();

    #[cfg(target_os = "windows")]
    vars.insert("PLUGIN_EXTENSION".to_owned(), "Windows".to_owned());
    #[cfg(target_os = "linux")]
    vars.insert("PLUGIN_EXTENSION".to_owned(), "Linux".to_owned());
    #[cfg(target_os = "macos")]
    vars.insert("PLUGIN_EXTENSION".to_owned(), "MACOS".to_owned());

    println!(
        "cargo:warning=Building MolgenDB MSSQL plugin for {} (dockerized={})",
        vars.get("PLUGIN_EXTENSION").map(String::as_str).unwrap_or("unknown"),
        dockerized
    );

    println!("cargo:rerun-if-env-changed=EZFBACKEND_DOCKERIZED");
}
