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

fn main() {
    let feature_enabled_docker_result = env::var("EZFBACKEND_DOCKERIZED");
    let feature_enabled_docker = match feature_enabled_docker_result {
        Ok(feature) => 1 == feature.parse::<i32>().unwrap(),
        Err(_) => false,
    };

    let mut vars: HashMap<String, String> = HashMap::new();

    if feature_enabled_docker {
        vars.insert("DOCKER_PLACEHOLDER".to_string(), "\"docker\"".to_string());
    } else {
        vars.insert("DOCKER_PLACEHOLDER".to_string(), "\"without_docker\"".to_string());
    }
}
