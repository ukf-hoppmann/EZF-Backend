/// Build script for the infrastructure library.
///
/// This script performs the following tasks:
/// - Checks if the environment variable `EZFBACKEND_DOCKERIZED` is set to `"1"`.
///   - If set, enables Docker-specific configuration.
///   - If not set or set to another value, uses a non-Docker configuration.
/// - Reads the `Cargo_template.toml` file and loads its contents as a string.
/// - Replaces the `"docker"` placeholder in the template with either `"docker"` or `"without_docker"`
///   depending on the Docker feature flag.
/// - Writes the modified contents to `Cargo.toml`.
///
/// # Panics
/// - If `Cargo_template.toml` cannot be read or converted to a string.
/// - If the placeholder replacement fails.
/// - If writing to `Cargo.toml` fails.
///
/// # Environment Variables
/// - `EZFBACKEND_DOCKERIZED`: Set to `"1"` to enable Docker-specific configuration.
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

    p!("-- a infrastructure library was built");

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
