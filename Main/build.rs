use std::env;
use std::fs;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let feature_enabled_result = env::var("EZFBACKEND_SWAGGERUI");
    let feature_enabled = match feature_enabled_result {
        Ok(feature) => feature.parse::<u8>().unwrap() > 0,
        Err(_) => false,
    };

    if feature_enabled {
        fs::copy("Cargo_swagger.toml", "Cargo.toml").expect("Konnte Cargo.toml nicht kopieren");
    } else {
        fs::copy("Cargo_noswagger.toml", "Cargo.toml").expect("Konnte Cargo.toml nicht kopieren");
    }
}
