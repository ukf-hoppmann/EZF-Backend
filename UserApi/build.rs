//! This build script (`build.rs`) customizes the build process for the User API library by dynamically generating the `Cargo.toml` file from a template (`Cargo_template.toml`).
//!
//! # Environment Variables
//! - `EZFBACKEND_DOCKERIZED`: If set to `"1"`, enables Docker-specific features in the build.
//! - `EZFBACKEND_LOGIN_REQUIRED`: If set to `"1"`, requires secure login for the API (default is enabled if the variable is not set).
//!
//! # Features
//! - Emits cargo build warnings indicating whether the build is with or without secure login, based on the enabled feature.
//!
//! # Template Processing
//! - Reads `Cargo_template.toml` and replaces the placeholders `"docker"` and `"login_required"` with values reflecting the current build configuration.
//! - Writes the processed content to `Cargo.toml` for use in the build.
//!
//! # Usage
//! This script is automatically invoked by Cargo during the build process. It should not be run manually.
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

    let feature_enabled_login_required_result = env::var("EZFBACKEND_LOGIN_REQUIRED");
    let feature_enabled_login_required = match feature_enabled_login_required_result {
        Ok(feature) => 1 == feature.parse::<i32>().unwrap(),
        Err(_) => true,
    };

    #[cfg(feature = "login_required")]
    p!("** [1] User API library with secure login for test or productive use was built",);
    #[cfg(feature = "no_login_required")]
    p!("** [1] User API library without secure login for development purposes was built",);

    let mut vars: HashMap<String, String> = HashMap::new();
    let cargo_vec = fs::read("Cargo_template.toml")
        .expect("Konnte Cargo_template.toml nicht lesen")
        .to_vec();
    let mut cargo_str =
        String::from_utf8(cargo_vec).expect("Konnte Cargo_template.toml nicht in String umwandeln");

    if feature_enabled_login_required {
        vars.insert(
            "LOGIN_PLACEHOLDER".to_string(),
            "\"login_required\"".to_string(),
        );
    } else {
        vars.insert(
            "LOGIN_PLACEHOLDER".to_string(),
            "\"no_login_required\"".to_string(),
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
    cargo_str = cargo_str.replace("\"login_required\"", vars.get("LOGIN_PLACEHOLDER").unwrap());

    fs::write("Cargo.toml", cargo_str.as_bytes()).expect("Konnte Cargo.toml nicht schreiben");
}
