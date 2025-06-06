use std::env;
use std::fs;

fn main() {
    let feature_enabled_result = env::var("EZFBACKEND_SWAGGERUI");
    let feature_enabled = match feature_enabled_result {
        Ok(feature) => 1 == feature.parse::<i32>().unwrap(),
        Err(_) => true,
    };

    if feature_enabled {
        fs::copy("Cargo_swagger.toml", "Cargo.toml").expect("Konnte Cargo.toml nicht kopieren");
    } else {
        fs::copy("Cargo_noswagger.toml", "Cargo.toml").expect("Konnte Cargo.toml nicht kopieren");
    }
}
