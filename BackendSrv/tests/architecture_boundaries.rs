//! Repository-level architecture regression tests.
//!
//! These tests intentionally inspect Cargo manifests rather than Rust `use` statements:
//! Cargo dependencies are the enforceable compile-time boundary between the components.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use toml::Value;

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("BackendSrv must be located directly below the repository root")
        .to_path_buf()
}

fn read_manifest(relative_path: &str) -> Value {
    let path = repository_root().join(relative_path);
    let contents = fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));

    toml::from_str(&contents)
        .unwrap_or_else(|error| panic!("cannot parse {}: {error}", path.display()))
}

fn dependency_names(relative_path: &str, section: &str) -> BTreeSet<String> {
    let manifest = read_manifest(relative_path);
    manifest
        .get(section)
        .and_then(Value::as_table)
        .map(|table| table.keys().cloned().collect())
        .unwrap_or_default()
}

fn assert_dependencies_absent(
    relative_path: &str,
    section: &str,
    forbidden: &[&str],
) {
    let actual = dependency_names(relative_path, section);
    let violations: Vec<_> = forbidden
        .iter()
        .copied()
        .filter(|dependency| actual.contains(*dependency))
        .collect();

    assert!(
        violations.is_empty(),
        "{} [{}] must not depend on {:?}; found dependencies: {:?}",
        relative_path,
        section,
        violations,
        actual
    );
}

fn assert_dependencies_present(relative_path: &str, section: &str, required: &[&str]) {
    let actual = dependency_names(relative_path, section);
    let missing: Vec<_> = required
        .iter()
        .copied()
        .filter(|dependency| !actual.contains(*dependency))
        .collect();

    assert!(
        missing.is_empty(),
        "{} [{}] is expected to depend on {:?}; found dependencies: {:?}",
        relative_path,
        section,
        missing,
        actual
    );
}

#[test]
fn root_workspace_explicitly_contains_the_runtime_configuration_crate() {
    let manifest = read_manifest("Cargo.toml");
    let members = manifest
        .get("workspace")
        .and_then(|workspace| workspace.get("members"))
        .and_then(Value::as_array)
        .expect("root Cargo.toml must declare workspace.members");
    let members: BTreeSet<String> = members
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();

    for expected in [
        "ApplicationConfig",
        "BackendSrv",
        "UserApi",
        "Infrastructure",
        "UseCases",
        "Plugins/PatientMaster",
        "Plugins/ProcessTracker",
        "Plugins/VariantFilter",
        "Plugins/Database/MolgenDB",
        "Plugin-Platform/PluginWorker",
    ] {
        assert!(
            members.contains(expected),
            "root workspace is missing expected member {expected}"
        );
    }

    for retired in [
        "Common",
        "Entities",
        "Plugins/Panels",
        "Plugins/Database/Onkostar",
        "odbc-rs",
    ] {
        assert!(
            !members.contains(retired),
            "retired crate {retired} must not re-enter the active workspace"
        );
    }

    let excludes = manifest
        .get("workspace")
        .and_then(|workspace| workspace.get("exclude"))
        .and_then(Value::as_array)
        .expect("root Cargo.toml must declare workspace.exclude");
    let excludes: BTreeSet<String> = excludes
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    for expected in ["Plugin-Platform", "odbc-rs"] {
        assert!(
            excludes.contains(expected),
            "root workspace must keep {expected} as an explicitly separate tree"
        );
    }
}

#[test]
fn retired_crate_manifests_are_removed() {
    for relative_path in [
        "Common/Cargo.toml",
        "Entities/Cargo.toml",
        "Plugins/Panels/Cargo.toml",
        "Plugins/Database/Onkostar/Cargo.toml",
    ] {
        assert!(
            !repository_root().join(relative_path).exists(),
            "obsolete Cargo manifest still exists: {relative_path}"
        );
    }
}

#[test]
fn domain_plugins_depend_on_contracts_not_backend_implementation_crates() {
    let forbidden = [
        "BackendSrv",
        "Infrastructure",
        "UserApi",
        "UseCases",
        "Common",
        "Entities",
        "MolgenDB",
        "Panels",
        "Onkostar",
    ];

    for manifest in [
        "Plugins/PatientMaster/Cargo.toml",
        "Plugins/ProcessTracker/Cargo.toml",
        "Plugins/VariantFilter/Cargo.toml",
    ] {
        assert_dependencies_absent(manifest, "dependencies", &forbidden);
        assert_dependencies_present(manifest, "dependencies", &["PluginContracts"]);
    }

    for manifest in [
        "Plugins/PatientMaster/Cargo.toml",
        "Plugins/ProcessTracker/Cargo.toml",
    ] {
        assert_dependencies_present(manifest, "dependencies", &["DatabaseContracts"]);
    }
}

#[test]
fn datasource_plugin_is_independent_of_backend_and_domain_plugin_implementations() {
    let forbidden = [
        "BackendSrv",
        "Infrastructure",
        "UserApi",
        "UseCases",
        "PluginHost",
        "PatientMaster",
        "ProcessTracker",
        "VariantFilter",
        "Common",
        "Entities",
        "Panels",
        "Onkostar",
    ];

    let manifest = "Plugins/Database/MolgenDB/Cargo.toml";
    assert_dependencies_absent(manifest, "dependencies", &forbidden);
    assert_dependencies_present(manifest, "dependencies", &["DatabaseContracts"]);
}

#[test]
fn backend_layers_do_not_link_concrete_plugin_implementations() {
    let plugin_implementations = ["PatientMaster", "ProcessTracker", "VariantFilter", "MolgenDB"];

    for manifest in [
        "BackendSrv/Cargo.toml",
        "UserApi/Cargo.toml",
        "Infrastructure/Cargo.toml",
        "UseCases/Cargo.toml",
    ] {
        assert_dependencies_absent(manifest, "dependencies", &plugin_implementations);
    }

    // Runtime configuration is a low-level contract and must not depend back on its consumers.
    assert_dependencies_absent(
        "ApplicationConfig/Cargo.toml",
        "dependencies",
        &["BackendSrv", "UserApi", "Infrastructure", "UseCases", "PluginHost"],
    );

    // UseCases stays below the API, infrastructure and host composition layers.
    assert_dependencies_absent(
        "UseCases/Cargo.toml",
        "dependencies",
        &["BackendSrv", "UserApi", "Infrastructure", "PluginHost"],
    );
    // Infrastructure is an adapter layer, not a dependency of the API or composition root.
    assert_dependencies_absent(
        "Infrastructure/Cargo.toml",
        "dependencies",
        &["BackendSrv", "UserApi"],
    );

    // BackendSrv is the composition root and owns the explicit PluginHost dependency.
    assert_dependencies_present("BackendSrv/Cargo.toml", "dependencies", &["PluginHost"]);
    // Infrastructure is an adapter layer and talks to plugins only via host/SDK contracts.
    assert_dependencies_present(
        "Infrastructure/Cargo.toml",
        "dependencies",
        &["PluginHost", "PluginContracts", "DatabaseContracts"],
    );
}

#[test]
fn user_api_does_not_depend_on_backend_composition_or_infrastructure_at_runtime() {
    assert_dependencies_absent(
        "UserApi/Cargo.toml",
        "dependencies",
        &["BackendSrv", "Infrastructure", "PatientMaster", "ProcessTracker", "VariantFilter", "MolgenDB"],
    );
}

#[test]
fn plugin_host_remains_independent_of_backend_and_domain_layers() {
    let forbidden = [
        "BackendSrv",
        "UserApi",
        "Infrastructure",
        "UseCases",
        "PatientMaster",
        "ProcessTracker",
        "VariantFilter",
        "MolgenDB",
    ];

    for manifest in [
        "Plugin-Platform/PluginHost/Cargo.toml",
        "Plugin-Platform/PluginExecutionCore/Cargo.toml",
        "Plugin-Platform/PluginIpc/Cargo.toml",
        "Plugin-Platform/PluginWorker/Cargo.toml",
        "Plugin-Platform/PluginTestHost/Cargo.toml",
        "Plugin-Platform/Plugin-SDK/PluginContracts/Cargo.toml",
        "Plugin-Platform/Plugin-SDK/PluginAbi/Cargo.toml",
        "Plugin-Platform/Plugin-SDK/DatabaseContracts/Cargo.toml",
        "Plugin-Platform/FilterContracts/Cargo.toml",
    ] {
        assert_dependencies_absent(manifest, "dependencies", &forbidden);
    }
}
