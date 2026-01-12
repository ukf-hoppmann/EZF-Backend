/// Build script for the Panels plugin.
///
/// This script performs the following tasks:
/// - Checks the `EZFBACKEND_DOCKERIZED` environment variable to determine if the build is for a dockerized environment.
/// - Reads the `Cargo_template.toml` file and replaces the `"docker"` placeholder with either `"docker"` or `"without_docker"`
///   depending on the environment variable.
/// - Writes the modified content to `Cargo.toml`.
///
/// # Environment Variables
/// - `EZFBACKEND_DOCKERIZED`: If set to `"1"`, enables docker-specific configuration.
///
/// # Panics
/// - If `Cargo_template.toml` cannot be read or converted to a string.
/// - If the placeholder replacement fails or `Cargo.toml` cannot be written.
///
/// # Example
/// ```sh
/// EZFBACKEND_DOCKERIZED=1 cargo build
/// ```
use std::collections::HashMap;
use std::env;
use std::fs;

macro_rules! p {
    ($($tokens: tt)*) => {
        println!("{}", format!($($tokens)*))
    }
}

fn main() {
    let feature_enabled_docker_result = env::var("EZFBACKEND_DOCKERIZED");
    let feature_enabled_docker = match feature_enabled_docker_result {
        Ok(feature) => 1 == feature.parse::<i32>().unwrap(),
        Err(_) => false,
    };

    p!("-- a panels plugin was built");

    let mut vars: HashMap<String, String> = HashMap::new();
    let cargo_vec = fs::read("Cargo_template.toml")
        .expect("Konnte Cargo_template.toml nicht lesen")
        .to_vec();
    let mut cargo_str =
        String::from_utf8(cargo_vec).expect("Konnte Cargo_template.toml nicht in String umwandeln");

    if feature_enabled_docker {
        vars.insert("DOCKER_PLACEHOLDER".to_string(), "\"docker\"".to_string());
    } else {
        vars.insert(
            "DOCKER_PLACEHOLDER".to_string(),
            "\"without_docker\"".to_string(),
        );
    }

    cargo_str = cargo_str.replace("\"docker\"", vars.get("DOCKER_PLACEHOLDER").unwrap());

    fs::write("Cargo.toml", cargo_str.as_bytes()).expect("Konnte Cargo.toml nicht schreiben");
}
