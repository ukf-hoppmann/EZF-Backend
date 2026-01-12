/// Build script for the UserApi crate.
///
/// This script customizes the generated `Cargo.toml` file based on environment variables
/// to enable or disable certain features, such as Docker support and UX testing mode.
///
/// # Environment Variables
///
/// - `EZFBACKEND_DOCKERIZED`:
///     - If set to `"1"`, enables Docker-related features.
///     - Any other value or unset disables Docker features.
/// - `EZFBACKEND_UX_TESTING`:
///     - If set to `"1"`, enables UX testing mode (disables secure login).
///     - Any other value or unset disables UX testing mode (enables secure login).
///
/// # Behavior
///
/// - Reads `Cargo_template.toml` and replaces placeholders:
///     - `"DOCKER_PLACEHOLDER"`: replaced with `"docker"` or `"without_docker"`
///     - `"UX_TESTING_PLACEHOLDER"`: replaced with `"ux_testing"` or `"no_ux_testing"`
/// - Writes the modified content to `Cargo.toml`.
///
/// # Build Output
///
/// - Emits a cargo warning indicating which feature set is being built, depending on the
///   enabled features.
///
/// # Panics
///
/// - Panics if `Cargo_template.toml` cannot be read or converted to a string.
/// - Panics if `Cargo.toml` cannot be written.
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

    let feature_enabled_ux_testing_result = env::var("EZFBACKEND_UX_TESTING");
    let feature_enabled_ux_testing = match feature_enabled_ux_testing_result {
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

    if feature_enabled_ux_testing {
        vars.insert(
            "UX_TESTING_PLACEHOLDER".to_string(),
            "\"ux_testing\"".to_string(),
        );
    } else {
        vars.insert(
            "UX_TESTING_PLACEHOLDER".to_string(),
            "\"no_ux_testing\"".to_string(),
        );
    }

    if feature_enabled_docker {
        vars.insert("DOCKER_PLACEHOLDER".to_string(), "\"docker\"".to_string());
    } else {
        vars.insert(
            "DOCKER_PLACEHOLDER".to_string(),
            "\"without_docker\"".to_string(),
        );
    }

    cargo_str = cargo_str.replace("\"docker\"", vars.get("DOCKER_PLACEHOLDER").unwrap());
    cargo_str = cargo_str.replace(
        "\"no_ux_testing\"",
        vars.get("UX_TESTING_PLACEHOLDER").unwrap(),
    );

    fs::write("Cargo.toml", cargo_str.as_bytes()).expect("Konnte Cargo.toml nicht schreiben");
}
