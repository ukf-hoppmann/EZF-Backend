//! Build script for the MolgenDB database plugin.

use std::collections::HashMap;

fn main() {
    let mut vars = HashMap::new();

    #[cfg(target_os = "windows")]
    vars.insert("PLUGIN_EXTENSION".to_owned(), "Windows".to_owned());
    #[cfg(target_os = "linux")]
    vars.insert("PLUGIN_EXTENSION".to_owned(), "Linux".to_owned());
    #[cfg(target_os = "macos")]
    vars.insert("PLUGIN_EXTENSION".to_owned(), "MACOS".to_owned());

    println!(
        "cargo:warning=Building MolgenDB MSSQL plugin for {}",
        vars.get("PLUGIN_EXTENSION").map(String::as_str).unwrap_or("unknown")
    );

    println!("cargo:rerun-if-env-changed=EZFBACKEND_DOCKERIZED");
}
