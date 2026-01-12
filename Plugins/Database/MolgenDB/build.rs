/// Build script for the MolgenDB plugin that customizes the generated `Cargo.toml` file
/// based on environment variables and enabled features.
///
/// # Functionality
/// - Checks if the `EZFBACKEND_DOCKERIZED` environment variable is set to `"1"`, indicating
///   that the build is intended for a Dockerized environment.
/// - Emits cargo build warnings indicating whether the `analysis_db` or `no_analysis_db`
///   feature is enabled.
/// - Reads a `Cargo_template.toml` file, replaces the `"docker"` placeholder with either
///   `"docker"` or `"without_docker"` depending on the environment, and writes the result
///   to `Cargo.toml`.
///
/// # Panics
/// - If `Cargo_template.toml` cannot be read or converted to a string.
/// - If the resulting `Cargo.toml` cannot be written.
///
/// # Environment Variables
/// - `EZFBACKEND_DOCKERIZED`: If set to `"1"`, enables Docker-specific configuration.
///
/// # Features
/// - `analysis_db`: Emits a warning that the analysis database feature is enabled.
/// - `no_analysis_db`: Emits a warning that the analysis database feature is disabled.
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

    #[cfg(feature = "analysis_db")]
    p!("-- a molgen database plugin with analysis database feature(s) was built",);
    #[cfg(feature = "no_analysis_db")]
    p!("-- a molgen database plugin without analysis database feature(s) was built",);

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
