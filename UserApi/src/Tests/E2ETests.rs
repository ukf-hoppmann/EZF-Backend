//! True end-to-end tests for the public HTTP surface.
//!
//! These tests deliberately start at Rocket's HTTP boundary and exercise the real request guards,
//! application services, plugin routing, and database capability. They are ignored by default
//! because the database-backed cases require a reachable MSSQL instance and real plugin config.
//!
//! Run with:
//!   cargo test -p UserApi e2e -- --ignored --test-threads=1
//!
#[cfg(test)]
pub(crate) mod e2e_tests {
    use crate::ApiHelper::{ ApiStartUp, AppState::AppState };
    use ApplicationConfig::MainConfig;
    use PluginHost::PluginHostInstance::{
        PluginExecutorSelection,
        PluginHostConfig,
        PluginHostInstance,
        PluginLoadPolicy,
        PluginRuntimeConfig,
        ProcessExecutorConfig,
    };
    use jsonwebtoken::{ encode, EncodingKey, Header };
    use openssl::rsa::Rsa;
    use rocket::{ http::{ Cookie, Status }, local::asynchronous::Client };
    use serde_json::json;
    use std::{
        collections::HashMap,
        env,
        fs,
        io::{ Read, Write },
        net::{ Shutdown, TcpListener, TcpStream },
        path::PathBuf,
        process::Command,
        sync::{ Arc, Mutex },
        thread,
        time::Duration,
    };

    const TEST_ISSUER: &str = "http://e2e-oidc.test/realms/ezf";
    const TEST_AUDIENCE: &str = "ezf-backend";
    const TEST_KID: &str = "e2e-test-key";
    const TEST_SESSION: &str = "e2e-session";
    const TEST_USER: &str = "e2e-user";
    const TEST_GROUP: &str = "mv/onco";

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    struct OidcStub {
        address: String,
        shutdown: Arc<std::sync::atomic::AtomicBool>,
        thread: Option<thread::JoinHandle<()>>,
    }

    impl OidcStub {
        fn start() -> Self {
            use std::sync::atomic::{ AtomicBool, Ordering };

            let listener = TcpListener::bind("127.0.0.1:0").expect(
                "OIDC stub must bind to a local port"
            );
            listener
                .set_nonblocking(true)
                .expect("OIDC stub listener must support non-blocking accept");
            let address = format!("http://{}", listener.local_addr().expect("stub address"));
            let shutdown = Arc::new(AtomicBool::new(false));
            let shutdown_thread = Arc::clone(&shutdown);

            let thread = thread::spawn(move || {
                while !shutdown_thread.load(Ordering::Acquire) {
                    match listener.accept() {
                        Ok((stream, _)) => handle_userinfo(stream),
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => {
                            break;
                        }
                    }
                }
            });

            Self { address, shutdown, thread: Some(thread) }
        }

        fn userinfo_url(&self) -> String {
            format!("{}/userinfo", self.address)
        }
    }

    impl Drop for OidcStub {
        fn drop(&mut self) {
            use std::sync::atomic::Ordering;
            self.shutdown.store(true, Ordering::Release);
            if let Some(thread) = self.thread.take() {
                let _ = TcpStream::connect(self.address.trim_start_matches("http://"));
                let _ = thread.join();
            }
        }
    }

    fn handle_userinfo(mut stream: TcpStream) {
        let mut request = Vec::new();
        let mut buffer = [0u8; 1024];
        loop {
            match stream.read(&mut buffer) {
                Ok(0) => {
                    break;
                }
                Ok(size) => {
                    request.extend_from_slice(&buffer[..size]);
                    if request.windows(4).any(|window| window == b"\r\n\r\n") {
                        break;
                    }
                    if request.len() > 16 * 1024 {
                        return;
                    }
                }
                Err(_) => {
                    return;
                }
            }
        }

        let request_line = String::from_utf8_lossy(&request)
            .lines()
            .next()
            .unwrap_or_default()
            .to_owned();

        let (status, body) = if request_line.starts_with("GET /userinfo ") {
            (200, json!({ "sub": TEST_USER, "name": "E2E User" }).to_string())
        } else {
            (404, json!({ "error": "not_found" }).to_string())
        };

        let response = format!(
            "HTTP/1.1 {status} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            if status == 200 {
                "OK"
            } else {
                "Not Found"
            },
            body.len(),
            body
        );
        let _ = stream.write_all(response.as_bytes());
        let _ = stream.shutdown(Shutdown::Both);
    }

    fn config(userinfo_url: String, whitelisted_resources: &[&str]) -> MainConfig {
        let mut authorization_lists = HashMap::new();
        for resource in whitelisted_resources {
            authorization_lists.insert(
                ApplicationConfig::MappingKey { key: (*resource).to_owned() },
                "WhiteList".to_owned()
            );
        }

        MainConfig {
            authorization_lists,
            allowedOrigins: vec!["https://et.localhost".to_owned()],
            deploymentlocation: "deployment".to_owned(),
            loglevel: "info".to_owned(),
            domain: Some("localhost".to_owned()),
            secureCookie: false,
            httpOnlyCookie: true,
            cookieExpireSeconds: 3600,
            baseUrlExtension: Some("/".to_owned()),
            oiidentitysource: "keycloak".to_owned(),
            oiallowinsecuretls: true,
            oisidkey: "sid".to_owned(),
            oisecretkeys: "jwks_uri;x5c".to_owned(),
            oiuserkeys: "sub;preferred_username;preferred_username;given_name;family_name".to_owned(),
            oiusergroupkeys: "groups;mv/onco".to_owned(),
            oildapconfigurationendpoint: "http://127.0.0.1/unused".to_owned(),
            oikeycloakbase: "http://127.0.0.1/unused".to_owned(),
            oirealm: "ezf".to_owned(),
            oiclientid: TEST_AUDIENCE.to_owned(),
            oiclientsecret: "e2e-secret".to_owned(),
            oiredirectendpoint: "http://127.0.0.1/redirect".to_owned(),
            oiuserinfo: userinfo_url,
            oilogoutendpoint: "http://127.0.0.1/logout".to_owned(),
            oiauthendpoint: "http://127.0.0.1/auth".to_owned(),
            oikeycloaktokenendpoint: "http://127.0.0.1/token".to_owned(),
            oildaptokenendpoint: "http://127.0.0.1/ldap-token".to_owned(),
            loginurl: "http://127.0.0.1/login".to_owned(),
            redirectafterlogin: "/".to_owned(),
            systemuser: "e2e-system".to_owned(),
            ..Default::default()
        }
    }

    struct JwtMaterial {
        private_key: EncodingKey,
        public_key: jsonwebtoken::DecodingKey,
    }

    fn jwt_material() -> JwtMaterial {
        let rsa = Rsa::generate(2048).expect("test RSA keypair must generate");
        let private_pem = rsa.private_key_to_pem().expect("private PEM must serialize");
        let public_pem = rsa.public_key_to_pem().expect("public PEM must serialize");
        JwtMaterial {
            private_key: EncodingKey::from_rsa_pem(&private_pem).expect("private key must parse"),
            public_key: jsonwebtoken::DecodingKey
                ::from_rsa_pem(&public_pem)
                .expect("public key must parse"),
        }
    }

    fn jwt(material: &JwtMaterial, audience: &str) -> String {
        let now = chrono::Utc::now().timestamp();
        let claims =
            json!({
        "sub": TEST_USER,
        "preferred_username": TEST_USER,
        "given_name": "E2E",
        "family_name": "User",
        "groups": [TEST_GROUP],
        "iss": TEST_ISSUER,
        "aud": audience,
        "iat": now,
        "exp": now + 3600
    });

        let mut header = Header::new(jsonwebtoken::Algorithm::RS256);
        header.kid = Some(TEST_KID.to_owned());
        encode(&header, &claims, &material.private_key).expect("E2E JWT must sign")
    }

    fn fixture_manifest() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("Plugin-Platform/PluginHost/tests/pluginhost_integration_fixture/Cargo.toml")
    }

    fn fixture_library_name() -> &'static str {
        #[cfg(target_os = "linux")]
        {
            "libpluginhost_integration_fixture.so"
        }
        #[cfg(target_os = "macos")]
        {
            "libpluginhost_integration_fixture.dylib"
        }
        #[cfg(target_os = "windows")]
        {
            "pluginhost_integration_fixture.dll"
        }
    }

    fn build_fixture() -> PathBuf {
        static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let id = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = env::temp_dir().join(format!("ezf-e2e-plugin-{}-{id}", std::process::id()));
        let target = root.join("target");
        fs::create_dir_all(&target).expect("fixture target directory must exist");

        let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let status = Command::new(cargo)
            .env_remove("EZF_TEST_PLUGIN_NAME")
            .arg("build")
            .arg("--manifest-path")
            .arg(fixture_manifest())
            .arg("--target-dir")
            .arg(&target)
            .arg("--quiet")
            .status()
            .expect("cargo must build the E2E plugin fixture");
        assert!(status.success(), "E2E fixture failed to build");

        target.join("debug").join(fixture_library_name())
    }

    fn test_app(config: MainConfig, plugin_host: Arc<PluginHostInstance>) -> AppState {
        let user_service = Infrastructure::UserIdentity::build_service_with_host(
            Arc::clone(&plugin_host)
        );
        AppState::from_shared_config_with_plugin_host(
            Arc::new(config),
            user_service,
            plugin_host,
            "BackendSrv test-version\n".to_owned()
        )
    }

    struct PluginGuard {
        _lock: std::sync::MutexGuard<'static, ()>,
        host: Arc<PluginHostInstance>,
    }

    impl PluginGuard {
        fn new() -> Self {
            let lock = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            let mut host_config = PluginHostConfig::default();
            host_config.plugin_root = PathBuf::from(ApplicationConfig::plugin_root_dir());
            host_config.executor = PluginExecutorSelection::InProcess;
            host_config.runtime = PluginRuntimeConfig::default();
            host_config.process_executor = ProcessExecutorConfig::default();
            let host = Arc::new(PluginHostInstance::new(host_config));
            host.register_database_executor(
                Infrastructure::Datasource::DatabaseExecutor::execute_database_callback,
                Infrastructure::Datasource::DatabaseExecutor::free_database_callback_buffer
            ).expect("E2E host database capability must register");
            Self { _lock: lock, host }
        }

        fn host(&self) -> Arc<PluginHostInstance> {
            Arc::clone(&self.host)
        }
    }

    impl Drop for PluginGuard {
        fn drop(&mut self) {
            for id in self.host.loaded_plugin_ids() {
                let _ = self.host.unload_plugin(id);
            }
        }
    }

    fn session_cookie() -> Cookie<'static> {
        Cookie::build((crate::ApiHelper::RequestGuards::SID_TOKEN, TEST_SESSION)).path("/").build()
    }

    fn build_authenticated_app(
        config: MainConfig,
        material: &JwtMaterial,
        plugin_host: Arc<PluginHostInstance>
    ) -> AppState {
        let identity = jwt(material, TEST_AUDIENCE);
        let access = jwt(material, TEST_AUDIENCE);
        let app_state = test_app(config, plugin_host);
        app_state.auth().install_test_verifier(TEST_ISSUER, TEST_KID, material.public_key.clone());
        app_state.auth().install_test_session(TEST_SESSION, TEST_AUDIENCE, &identity, &access);
        app_state
    }

    #[rocket::async_test]
    #[ignore = "requires a reachable MSSQL database and deployed/buildable database plugin"]
    async fn e2e_get_patient_list_is_http_auth_usecase_db() {
        let plugin_guard = PluginGuard::new();
        let plugin_host = plugin_guard.host();
        let root = PathBuf::from(ApplicationConfig::home_dir());
        assert!(!root.as_os_str().is_empty(), "EZFBACKEND_HOME must be set for DB E2E tests");

        plugin_host
            .load_database_plugins()
            .expect("MolgenDB database plugin discovery must complete");
        assert!(plugin_host.has_database_plugin(), "a database data-source plugin must be loaded");

        let oidc = OidcStub::start();
        let config = config(oidc.userinfo_url(), &["/getPatientList"]);
        let material = jwt_material();
        let app_state = build_authenticated_app(config, &material, Arc::clone(&plugin_host));

        let routes = ApiStartUp::prepareRocketRoutes(&plugin_host.plugin_catalog(), "/").expect(
            "E2E routes must prepare"
        );
        let rocket = ApiStartUp::preapreRocketRestApi(
            false,
            ApiStartUp::prepareRocketConfig(),
            routes,
            app_state
        );
        let client = Client::tracked(rocket).await.expect("Rocket client must start");

        let response = client.get("/getPatientList").cookie(session_cookie()).dispatch().await;

        assert_eq!(response.status(), Status::Ok);
        let body = response.into_string().await.unwrap_or_default();
        let patients: Vec<serde_json::Value> = serde_json
            ::from_str(&body)
            .expect("patient list response must be JSON");
        assert!(!patients.is_empty(), "real E2E database should contain test patients");
    }

    #[rocket::async_test]
    async fn e2e_plugin_request_without_session_is_rejected_before_plugin_execution() {
        let oidc = OidcStub::start();
        let config = config(oidc.userinfo_url(), &["/pluginhost-integration/ping"]);
        let fixture = build_fixture();
        let plugin_guard = PluginGuard::new();
        let plugin_host = plugin_guard.host();
        plugin_host.load_plugin_file(&fixture).expect("plugin fixture must load");

        let routes = ApiStartUp::prepareRocketRoutes(&plugin_host.plugin_catalog(), "/").expect(
            "routes must prepare with plugin catalog"
        );
        let rocket = ApiStartUp::preapreRocketRestApi(
            false,
            ApiStartUp::prepareRocketConfig(),
            routes,
            test_app(config, Arc::clone(&plugin_host))
        );
        let client = Client::tracked(rocket).await.expect("Rocket client must start");

        let response = client.get("/pluginhost-integration/ping").dispatch().await;

        assert_eq!(response.status(), Status::Unauthorized);
    }

    #[rocket::async_test]
    async fn e2e_plugin_request_is_http_auth_plugin() {
        let oidc = OidcStub::start();
        let config = config(oidc.userinfo_url(), &["/pluginhost-integration/ping"]);
        let material = jwt_material();
        let fixture = build_fixture();
        let plugin_guard = PluginGuard::new();
        let plugin_host = plugin_guard.host();

        plugin_host.load_plugin_file(&fixture).expect("plugin fixture must load");
        let app_state = build_authenticated_app(config, &material, Arc::clone(&plugin_host));

        let routes = ApiStartUp::prepareRocketRoutes(&plugin_host.plugin_catalog(), "/").expect(
            "routes must prepare with plugin catalog"
        );
        let rocket = ApiStartUp::preapreRocketRestApi(
            false,
            ApiStartUp::prepareRocketConfig(),
            routes,
            app_state
        );
        let client = Client::tracked(rocket).await.expect("Rocket client must start");

        let response = client
            .get("/pluginhost-integration/ping")
            .cookie(session_cookie())
            .dispatch().await;

        assert_eq!(response.status(), Status::Ok);
        let payload: serde_json::Value = serde_json
            ::from_str(&response.into_string().await.unwrap_or_default())
            .expect("plugin response must be JSON");
        assert_eq!(payload["plugin"], "PluginHostIntegration");
        assert_eq!(payload["endpoint"], "ping");
    }

    #[rocket::async_test]
    #[ignore = "requires a reachable MSSQL database and production plugins"]
    async fn e2e_process_tracker_request_is_http_auth_plugin_db() {
        let plugin_guard = PluginGuard::new();
        let plugin_host = plugin_guard.host();
        let root = PathBuf::from(ApplicationConfig::home_dir());
        assert!(!root.as_os_str().is_empty(), "EZFBACKEND_HOME must be set for DB E2E tests");

        let plugin_root = ApplicationConfig::plugin_root_dir();
        let report = plugin_host
            .load_plugins_with_policy(&plugin_root, PluginLoadPolicy::optional_all())
            .expect("production plugin discovery must complete");
        assert!(
            report.loaded.iter().any(|name| name.eq_ignore_ascii_case("ProcessTracker")) ||
                plugin_host
                    .is_plugin_loaded("ProcessTracker", &plugin_root)
                    .expect("ProcessTracker load state must be readable"),
            "ProcessTracker must be available for the plugin E2E test"
        );
        plugin_host
            .load_database_plugins()
            .expect("MolgenDB database plugin discovery must complete");
        assert!(plugin_host.has_database_plugin(), "a database data-source plugin must be loaded");

        let oidc = OidcStub::start();
        let config = config(oidc.userinfo_url(), &["/getProcessListById"]);
        let material = jwt_material();
        let app_state = build_authenticated_app(config, &material, Arc::clone(&plugin_host));

        let routes = ApiStartUp::prepareRocketRoutes(&plugin_host.plugin_catalog(), "/").expect(
            "routes must prepare"
        );
        let rocket = ApiStartUp::preapreRocketRestApi(
            false,
            ApiStartUp::prepareRocketConfig(),
            routes,
            app_state
        );
        let client = Client::tracked(rocket).await.expect("Rocket client must start");

        let response = client
            .get("/getProcessListById?query=template%3Dtrue%26includeInactives%3Dfalse")
            .cookie(session_cookie())
            .dispatch().await;

        assert_eq!(response.status(), Status::Ok);
        let body = response.into_string().await.unwrap_or_default();
        let payload: serde_json::Value = serde_json
            ::from_str(&body)
            .expect("ProcessTracker response must be JSON");
        assert!(payload.is_array() || payload.is_null());
    }
}
