/// This build script customizes the `Cargo.toml` file based on environment variables.
///
/// It reads a template file `Cargo_template.toml`, replaces placeholders for Swagger UI and Docker support,
/// and writes the result to `Cargo.toml`.
///
/// # Environment Variables
/// - `EZFBACKEND_SWAGGERUI`: If set to `"1"`, enables Swagger UI support by replacing the `swagger` placeholder.
///   Otherwise, replaces it with `noswagger`.
/// - `EZFBACKEND_DOCKERIZED`: If set to `"1"`, enables Docker support by replacing the `docker` placeholder.
///   Otherwise, replaces it with `without_docker`.
///
/// # Placeholders
/// - `swagger`: Replaced with either `"swagger"` or `"noswagger"` depending on `EZFBACKEND_SWAGGERUI`.
/// - `docker`: Replaced with either `"docker"` or `"without_docker"` depending on `EZFBACKEND_DOCKERIZED`.
///
/// # Panics
/// Panics if `Cargo_template.toml` cannot be read or converted to a string, or if `Cargo.toml` cannot be written.
///
/// # Example
/// ```sh
/// EZFBACKEND_SWAGGERUI=1 EZFBACKEND_DOCKERIZED=0 cargo build
/// ```
use std::collections::HashMap;
use std::env;
use std::fs;

macro_rules! p {
    ($($tokens: tt)*) => {
        println!("cargo::warning={}", format!($($tokens)*))
    }
}

fn main() {
    let profile = std::env::var("PROFILE").unwrap();
    match profile.as_str() {
        "debug" => (),
        "release" => (),
        _ => (),
    }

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
        vars.insert("SWAGGER_PLACEHOLDER".to_string(), "swagger".to_string());
        vars.insert("FEATURE_SWAGGER_HINT".to_string(), "on".to_string());
    } else {
        vars.insert("SWAGGER_PLACEHOLDER".to_string(), "noswagger".to_string());
        vars.insert("FEATURE_SWAGGER_HINT".to_string(), "off".to_string());
    }

    if feature_enabled_docker {
        vars.insert("DOCKER_PLACEHOLDER".to_string(), "docker".to_string());
        vars.insert("FEATURE_DOCKER_HINT".to_string(), "on".to_string());
    } else {
        vars.insert(
            "DOCKER_PLACEHOLDER".to_string(),
            "without_docker".to_string(),
        );
        vars.insert("FEATURE_DOCKER_HINT".to_string(), "off".to_string());
    }

    p!(
        "-- a {} backend service with following main features -- dockerization: {}, swagger ui: {} -- was built",
        profile,
        vars.get("FEATURE_DOCKER_HINT").unwrap(),
        vars.get("FEATURE_SWAGGER_HINT").unwrap()
    );

    cargo_str = cargo_str.replace("swagger", vars.get("SWAGGER_PLACEHOLDER").unwrap());
    cargo_str = cargo_str.replace("docker", vars.get("DOCKER_PLACEHOLDER").unwrap());

    fs::write("Cargo.toml", cargo_str.as_bytes()).expect("Konnte Cargo.toml nicht schreiben");
}
