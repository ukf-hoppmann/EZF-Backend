//! Repository-level architecture regression tests.
//!
//! These tests intentionally inspect Cargo manifests rather than Rust `use` statements:
//! Cargo dependencies are the enforceable compile-time boundary between the components.

use std::collections::BTreeSet;
use std::fs;
use std::path::{ Path, PathBuf };

use toml::Value;

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("BackendSrv must be located directly below the repository root")
        .to_path_buf()
}

fn read_manifest(relative_path: &str) -> Value {
    let path = repository_root().join(relative_path);
    let contents = fs
        ::read_to_string(&path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));

    toml::from_str(&contents).unwrap_or_else(|error|
        panic!("cannot parse {}: {error}", path.display())
    )
}

fn dependency_names(relative_path: &str, section: &str) -> BTreeSet<String> {
    let manifest = read_manifest(relative_path);
    manifest
        .get(section)
        .and_then(Value::as_table)
        .map(|table| table.keys().cloned().collect())
        .unwrap_or_default()
}

fn assert_dependencies_absent(relative_path: &str, section: &str, forbidden: &[&str]) {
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
        "Contracts/ProcessDataset",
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
        assert!(members.contains(expected), "root workspace is missing expected member {expected}");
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

    for manifest in ["Plugins/PatientMaster/Cargo.toml", "Plugins/ProcessTracker/Cargo.toml"] {
        assert_dependencies_present(manifest, "dependencies", &["DatabaseContracts"]);
    }
    assert_dependencies_present(
        "Plugins/ProcessTracker/Cargo.toml",
        "dependencies",
        &["ProcessDatasetContracts"]
    );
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
        &["BackendSrv", "UserApi", "Infrastructure", "UseCases", "PluginHost"]
    );

    // UseCases stays below the API, infrastructure and host composition layers.
    assert_dependencies_absent(
        "UseCases/Cargo.toml",
        "dependencies",
        &["BackendSrv", "UserApi", "Infrastructure", "PluginHost"]
    );
    // Infrastructure is an adapter layer, not a dependency of the API or composition root.
    assert_dependencies_absent(
        "Infrastructure/Cargo.toml",
        "dependencies",
        &["BackendSrv", "UserApi"]
    );

    // BackendSrv is the composition root and owns the explicit PluginHost dependency.
    assert_dependencies_present("BackendSrv/Cargo.toml", "dependencies", &["PluginHost"]);
    // Infrastructure uses generic runtime contracts and only explicitly scoped application
    // contracts where a backend integration crosses the plugin boundary.
    assert_dependencies_present(
        "Infrastructure/Cargo.toml",
        "dependencies",
        &["PluginHost", "PluginContracts", "DatabaseContracts", "ProcessDatasetContracts"]
    );
}

#[test]
fn user_api_does_not_depend_on_backend_composition_or_infrastructure_at_runtime() {
    assert_dependencies_absent(
        "UserApi/Cargo.toml",
        "dependencies",
        &[
            "BackendSrv",
            "Infrastructure",
            "PatientMaster",
            "ProcessTracker",
            "VariantFilter",
            "MolgenDB",
        ]
    );
}

#[test]
fn process_dataset_contract_is_outside_the_generic_plugin_sdk() {
    // The domain integration contract is shared by the backend adapter and the provider
    // implementation, but it must never become a dependency of the generic SDK.
    assert_dependencies_present(
        "Infrastructure/Cargo.toml",
        "dependencies",
        &["ProcessDatasetContracts"]
    );
    assert_dependencies_present(
        "Plugins/ProcessTracker/Cargo.toml",
        "dependencies",
        &["ProcessDatasetContracts"]
    );
    assert_dependencies_absent(
        "Plugin-Platform/Plugin-SDK/PluginContracts/Cargo.toml",
        "dependencies",
        &["ProcessDatasetContracts"]
    );

    let root = repository_root();
    let sdk_lib = fs::read_to_string(
        root.join("Plugin-Platform/Plugin-SDK/PluginContracts/src/lib.rs")
    ).expect("PluginContracts lib.rs must be readable");
    assert!(
        !sdk_lib.contains("DatasetTransferContract"),
        "generic PluginContracts must not export application dataset-transfer contracts"
    );
    assert!(
        !root.join("Plugin-Platform/Plugin-SDK/PluginContracts/src/DatasetTransferContract.rs").exists(),
        "application dataset-transfer contract must not live in Plugin-SDK"
    );

    fn assert_sdk_tree_is_plugin_and_application_neutral(path: &Path) {
        if path.is_dir() {
            if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name == ".git" || name == "target")
            {
                return;
            }
            for entry in fs::read_dir(path).expect("SDK directory must be readable") {
                let entry = entry.expect("SDK directory entry must be readable");
                assert_sdk_tree_is_plugin_and_application_neutral(&entry.path());
            }
            return;
        }
        let Ok(contents) = fs::read_to_string(path) else {
            return;
        };
        for forbidden in [
            "PatientMaster",
            "ProcessTracker",
            "VariantFilter",
            "MolgenDB",
            "importDataset",
            "exportDataset",
            "/importDataset",
            "/exportDataset",
            "getPatientList",
            "persistPatient",
            "getTableRowCount",
            "/getPatientList",
            "/persistPatient",
            "/getTableRowCount",
            "table=patients",
            "patient master data",
            "DATASET_TRANSFER_CONTRACT_VERSION",
        ] {
            assert!(
                !contents.contains(forbidden),
                "generic Plugin-SDK file {} contains application/plugin-specific term {forbidden}",
                path.display()
            );
        }
    }
    assert_sdk_tree_is_plugin_and_application_neutral(
        &root.join("Plugin-Platform/Plugin-SDK")
    );

    let contract_manifest = "Contracts/ProcessDataset/Cargo.toml";
    assert_dependencies_absent(
        contract_manifest,
        "dependencies",
        &["PluginContracts", "PluginHost", "ProcessTracker", "Infrastructure", "BackendSrv"]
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
        "ProcessDatasetContracts",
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

#[test]
fn backend_srv_is_the_single_owner_of_api_plugin_lifecycle() {
    let root = repository_root();
    let api_startup_path = root.join("UserApi/src/ApiHelper/ApiStartUp.rs");
    let api_startup = fs
        ::read_to_string(&api_startup_path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", api_startup_path.display()));

    for forbidden in [
        ".load_plugins_with_policy_and_config(",
        ".load_database_plugins_with_config(",
        ".unload_plugin(",
    ] {
        assert!(
            !api_startup.contains(forbidden),
            "UserApi startup/lifecycle must not own plugin loading or unloading ({forbidden})"
        );
    }

    let backend_main_path = root.join("BackendSrv/src/main.rs");
    let backend_main = fs
        ::read_to_string(&backend_main_path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", backend_main_path.display()));
    let load_position = backend_main
        .find("plugin_runtime::load_api_plugins(plugin_host.as_ref())")
        .expect("BackendSrv must initialize API plugins before starting UserApi");
    let api_start_position = backend_main
        .find("ApiStartUp::startApi(swagger, app_state)")
        .expect("BackendSrv must start the API after plugin initialization");
    assert!(
        load_position < api_start_position,
        "API plugins must be initialized before UserApi constructs its routes"
    );
    assert!(
        backend_main.contains("plugin_runtime::shutdown_plugin_host(plugin_host.as_ref())"),
        "BackendSrv must own the single post-operation plugin cleanup path"
    );

    let runtime_path = root.join("BackendSrv/src/plugin_runtime.rs");
    let runtime = fs
        ::read_to_string(&runtime_path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", runtime_path.display()));
    assert!(runtime.contains("fn load_api_plugins("));
    assert!(runtime.contains("fn shutdown_plugin_host("));
    assert!(runtime.contains("loaded_plugin_ids_in_shutdown_order()"));

    let functions_path = root.join("BackendSrv/src/functions.rs");
    let functions = fs
        ::read_to_string(&functions_path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", functions_path.display()));
    assert!(
        !functions.contains(".load_plugins_with_policy") &&
            !functions.contains(".load_database_plugins"),
        "CLI helpers must delegate plugin discovery to BackendSrv::plugin_runtime"
    );
    let api_bootstrap = runtime
        .split("pub(crate) fn load_api_plugins(")
        .nth(1)
        .expect("API plugin bootstrap function must exist");
    let datasource_load_position = api_bootstrap
        .find("match load_database_plugins(plugin_host)")
        .expect("API bootstrap must initialize the DataSource provider");
    let domain_load_position = api_bootstrap
        .find("let plugin_report = load_domain_plugins(plugin_host)")
        .expect("API bootstrap must initialize Domain plugins");
    assert!(
        datasource_load_position < domain_load_position,
        "API startup must register DataSource providers before Domain dependants"
    );
}

#[test]
fn process_executor_implementation_is_split_into_internal_responsibility_modules() {
    let root = repository_root();
    let facade_path = root.join("Plugin-Platform/PluginHost/src/PluginManager/executor/process.rs");
    let facade = fs
        ::read_to_string(&facade_path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", facade_path.display()));

    for module in ["capability_broker", "ipc", "launch", "pool", "worker"] {
        assert!(
            facade.contains(&format!("mod {module};")),
            "process executor facade is missing internal module {module}"
        );
        let module_path = root.join(
            format!("Plugin-Platform/PluginHost/src/PluginManager/executor/process/{module}.rs")
        );
        assert!(
            module_path.is_file(),
            "process executor module file does not exist: {}",
            module_path.display()
        );
    }

    assert!(
        facade.lines().count() < 160,
        "process.rs should remain a small facade rather than regrowing into a monolithic implementation"
    );
}
