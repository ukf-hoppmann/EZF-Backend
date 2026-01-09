/// This build script reads a template Cargo.toml file (`Cargo_template.toml`), replaces a placeholder
/// string ("docker") with either "docker" or "without_docker" depending on the `EZFBACKEND_DOCKERIZED`
/// environment variable, and writes the result to `Cargo.toml`.
///
/// - If `EZFBACKEND_DOCKERIZED` is set to "1", the placeholder is replaced with "docker".
/// - Otherwise, it is replaced with "without_docker".
///
/// # Panics
/// Panics if:
/// - The template file cannot be read.
/// - The template file cannot be converted to a UTF-8 string.
/// - The resulting `Cargo.toml` cannot be written.
///
/// # Environment Variables
/// - `EZFBACKEND_DOCKERIZED`: Controls whether the build is considered "dockerized".
use std::collections::HashMap;
use std::env;
use std::fs;

macro_rules! p {
    ($($tokens: tt)*) => {
        println!("cargo::warning={}", format!($($tokens)*))
    }
}

fn main() {
    let feature_enabled_docker_result = env::var("EZFBACKEND_DOCKERIZED");
    let feature_enabled_docker = match feature_enabled_docker_result {
        Ok(feature) => 1 == feature.parse::<i32>().unwrap(),
        Err(_) => false,
    };

    #[cfg(feature = "no_ux_testing")]
    p!("-- a user API library with a feature to secure login was built for normal use",);
    #[cfg(feature = "ux_testing")]
    p!("-- a user API library without a feature to secure login was built for UX testing purposes",);

    let mut vars: HashMap<String, String> = HashMap::new();
    let cargo_vec = fs::read("Cargo_template.toml")
        .expect("Konnte Cargo_template.toml nicht lesen")
        .to_vec();
    let mut cargo_str =
        String::from_utf8(cargo_vec).expect("Konnte Cargo_template.toml nicht in String umwandeln");

    if feature_enabled_docker {
        vars.insert("DOCKER_PLACEHOLDER".to_string(), "docker".to_string());
    } else {
        vars.insert(
            "DOCKER_PLACEHOLDER".to_string(),
            "without_docker".to_string(),
        );
    }

    cargo_str = cargo_str.replace("docker", vars.get("DOCKER_PLACEHOLDER").unwrap());

    fs::write("Cargo.toml", cargo_str.as_bytes()).expect("Konnte Cargo.toml nicht schreiben");
}
