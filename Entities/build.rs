/// Build script for the entities library.
///
/// This script performs the following tasks:
/// - Checks if the `EZFBACKEND_DOCKERIZED` environment variable is set to "1" to determine if Docker support is enabled.
/// - Prints a message indicating that the entities library was built.
/// - Reads the `Cargo_template.toml` file and loads its contents as a string.
/// - Depending on whether Docker support is enabled, replaces the `"docker"` placeholder in the template with either `"docker"` or `"without_docker"`.
/// - Writes the modified contents to `Cargo.toml`.
///
/// # Panics
/// - If `Cargo_template.toml` cannot be read or converted to a string.
/// - If the modified `Cargo.toml` cannot be written.
/// - If the value of `EZFBACKEND_DOCKERIZED` is not a valid integer when set.
///
/// # Environment Variables
/// - `EZFBACKEND_DOCKERIZED`: Set to "1" to enable Docker support, any other value or unset disables it.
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

    p!("-- a entities library was built",);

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
