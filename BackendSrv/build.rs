/// Build script for configuring the Cargo.toml file based on environment variables.
///
/// This script reads a template Cargo file (`Cargo_template.toml`), replaces placeholders
/// for optional features (Swagger UI and Dockerization), and writes the result to `Cargo.toml`.
///
/// # Environment Variables
/// - `EZFBACKEND_SWAGGERUI`: If set to "1", enables Swagger UI support.
/// - `EZFBACKEND_DOCKERIZED`: If set to "1", enables Dockerization support.
///
/// # Placeholders in Cargo_template.toml
/// - `"swagger"`: Replaced with `"swagger"` or `"noswagger"` depending on Swagger UI feature.
/// - `"docker"`: Replaced with `"docker"` or `"without_docker"` depending on Dockerization feature.
///
/// # Output
/// - Prints a cargo warning summarizing the build profile and enabled features.
/// - Writes the processed template to `Cargo.toml`.
///
/// # Panics
/// - If `Cargo_template.toml` cannot be read or converted to a string.
/// - If `Cargo.toml` cannot be written.
use std::collections::HashMap;
use std::env;
use std::fs;

macro_rules! p {
    ($($tokens: tt)*) => {
        println!("cargo::warning={}", format!($($tokens)*))
    }
}

fn main() {
    let mut profile = std::env::var("PROFILE").unwrap();
    profile = match profile.as_str() {
        "debug" => "Debug".to_string(),
        "release" => "Release".to_string(),
        _ => String::default(),
    };

    let feature_enabled_swagger_result = env::var("EZFBACKEND_SWAGGERUI");
    let feature_enabled_swagger = match feature_enabled_swagger_result {
        Ok(feature) => 1 == feature.parse::<i32>().unwrap(),
        Err(_) => false,
    };

    let feature_enabled_docker_result = env::var("EZFBACKEND_DOCKERIZED");
    let feature_enabled_docker = match feature_enabled_docker_result {
        Ok(feature) => 1 == feature.parse::<i32>().unwrap(),
        Err(_) => false,
    };

    let mut vars: HashMap<String, String> = HashMap::new();
    let cargo_vec = fs::read("Cargo_template.toml")
        .expect("Konnte Cargo_template.toml nicht lesen")
        .to_vec();
    let mut cargo_str =
        String::from_utf8(cargo_vec).expect("Konnte Cargo_template.toml nicht in String umwandeln");

    if feature_enabled_swagger {
        vars.insert("SWAGGER_PLACEHOLDER".to_string(), "\"swagger\"".to_string());
        vars.insert("FEATURE_SWAGGER_HINT".to_string(), "on".to_string());
    } else {
        vars.insert(
            "SWAGGER_PLACEHOLDER".to_string(),
            "\"noswagger\"".to_string(),
        );
        vars.insert("FEATURE_SWAGGER_HINT".to_string(), "off".to_string());
    }

    if feature_enabled_docker {
        vars.insert("DOCKER_PLACEHOLDER".to_string(), "\"docker\"".to_string());
        vars.insert("FEATURE_DOCKER_HINT".to_string(), "on".to_string());
    } else {
        vars.insert(
            "DOCKER_PLACEHOLDER".to_string(),
            "\"without_docker\"".to_string(),
        );
        vars.insert("FEATURE_DOCKER_HINT".to_string(), "off".to_string());
    }

    p!(
        "** [1] {} backend service with following main features -- dockerization: {}, swagger ui: {} -- was built",
        profile,
        vars.get("FEATURE_DOCKER_HINT").unwrap(),
        vars.get("FEATURE_SWAGGER_HINT").unwrap()
    );

    cargo_str = cargo_str.replace("\"swagger\"", vars.get("SWAGGER_PLACEHOLDER").unwrap());
    cargo_str = cargo_str.replace("\"docker\"", vars.get("DOCKER_PLACEHOLDER").unwrap());

    fs::write("Cargo.toml", cargo_str.as_bytes()).expect("Konnte Cargo.toml nicht schreiben");
}
