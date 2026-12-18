/// Integration tests for the REST API endpoints.
///
/// This module contains comprehensive tests for API functionality including:
/// - Authentication and authorization checks on protected endpoints
/// - OIDC/Keycloak OAuth 2.0 flow (login, redirect, authorization)
/// - Public endpoint accessibility
/// - CORS preflight request handling
///
/// # Test Coverage
///
/// ## Protected Endpoints
/// Tests that all protected endpoints properly reject unauthenticated requests
/// with appropriate HTTP status codes (401 Unauthorized, 403 Forbidden, 400 Bad Request, or 404 Not Found).
/// Protected endpoints include patient data retrieval, process/form management, and persistence operations.
///
/// ## Authentication Flow
/// - `public_login_url_endpoint_returns_backend_login_route`: Verifies the login URL endpoint returns a valid route
/// - `login_endpoint_redirects_to_keycloak_authorization_endpoint`: Confirms redirect to Keycloak with correct OAuth parameters
/// - `redirect_endpoint_rejects_missing_oauth_state_cookie`: Validates state cookie requirement for OAuth callback
/// - `redirect_endpoint_forwards_keycloak_errors_as_bad_request`: Ensures error propagation from Keycloak
///
/// ## General API
/// - `version_endpoint_is_registered`: Verifies version endpoint availability
///
/// ## CORS Handling
/// - `cors_preflight_allows_configured_origin`: Validates CORS preflight for allowed origins
/// - `cors_preflight_rejects_unknown_origin`: Ensures CORS preflight rejects unauthorized origins
///
/// # Configuration
/// Tests use a test-specific configuration with Keycloak as the identity provider and
/// secure, HTTP-only cookies for session management.
#[cfg(test)]
mod tests {
    use crate::{ ApiHelper::{ ApiStartUp, AppState::AppState } };
    use ApplicationConfig::MainConfig;
    use PluginHost::PluginHostInstance::{
        PluginExecutorSelection,
        PluginHostConfig,
        PluginHostInstance,
        PluginLoadPolicy,
        PluginRuntimeConfig,
        ProcessExecutorConfig,
    };
    use std::{ ops::Deref, path::PathBuf, sync::{ Arc, Mutex, MutexGuard } };
    use rocket::{
        http::{ ContentType, Header, Status },
        local::blocking::{ Client, LocalResponse },
    };

    const BASE: &str = "/";

    #[derive(Clone, Copy)]
    enum HttpMethod {
        Get,
        Post,
    }

    struct EndpointCase {
        method: HttpMethod,
        uri: &'static str,
        body: Option<&'static str>,
    }

    fn test_config() -> MainConfig {
        MainConfig {
            allowedOrigins: vec!["https://et.localhost".into()],
            deploymentlocation: "deployment".into(),
            loglevel: "info".into(),
            domain: Some("localhost".into()),
            secureCookie: true,
            httpOnlyCookie: true,
            cookieExpireSeconds: 28800,
            baseUrlExtension: Some(BASE.into()),
            oiidentitysource: "auto".into(),
            oiallowinsecuretls: true,
            oisidkey: "sid".into(),
            oisecretkeys: "jwks_uri;x5c".into(),
            oiuserkeys: "sub;unique_name;preferred_username;given_name;family_name".into(),
            oiusergroupkeys: "groups;et-users;mv/onco;mv/humgen".into(),
            oildapconfigurationendpoint: "https://auth-adfs.uniklinik-freiburg.de/adfs/.well-known/openid-configuration".into(),
            oikeycloakbase: "https://keycloak.localhost".into(),
            oirealm: "ldap-test".into(),
            oiclientid: "ezf-backend".into(),
            oiclientsecret: "caAB6ayJiuFzkdug0qZqIn64L0H1DHfM".into(),
            oiredirectendpoint: "https://backend.et.localhost/redirect".into(),
            oiuserinfo: "{}/realms/{}/protocol/openid-connect/userinfo".into(),
            oilogoutendpoint: "{}/realms/{}/protocol/openid-connect/logout?client_id={}&post_logout_redirect_uri=https://et.localhost/".into(),
            oiauthendpoint: "{}/realms/{}/protocol/openid-connect/auth".into(),
            oikeycloaktokenendpoint: "{}/realms/{}/protocol/openid-connect/token".into(),
            oildaptokenendpoint: "{}/realms/{}/broker/ukl-oidc/token".into(),
            loginurl: "https://backend.et.localhost/login".into(),
            redirectafterlogin: "https://et.localhost/".into(),
            ..Default::default()
        }
    }

    static TEST_LOCK: Mutex<()> = Mutex::new(());
    #[cfg(all(feature = "component-test-auth", debug_assertions))]
    static COMPONENT_AUTH_ENV_LOCK: Mutex<()> = Mutex::new(());

    struct PluginTestGuard {
        _lock: MutexGuard<'static, ()>,
        host: Arc<PluginHostInstance>,
    }

    impl PluginTestGuard {
        fn new() -> Self {
            // A failed API assertion must not cascade into unrelated test failures. Each test
            // nevertheless receives a fresh runtime and catalog rather than sharing global state.
            let lock = TEST_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            let mut config = PluginHostConfig::default();
            config.plugin_root = PathBuf::from(ApplicationConfig::plugin_root_dir());
            config.executor = PluginExecutorSelection::InProcess;
            config.runtime = PluginRuntimeConfig::default();
            config.process_executor = ProcessExecutorConfig::default();
            let host = Arc::new(PluginHostInstance::new(config));
            host.register_database_executor(
                Infrastructure::Datasource::DatabaseExecutor::execute_database_callback,
                Infrastructure::Datasource::DatabaseExecutor::free_database_callback_buffer
            ).expect("API test host database capability must register");
            Self { _lock: lock, host }
        }

        fn host(&self) -> Arc<PluginHostInstance> {
            Arc::clone(&self.host)
        }
    }

    impl Drop for PluginTestGuard {
        fn drop(&mut self) {
            for id in self.host.loaded_plugin_ids() {
                let _ = self.host.unload_plugin(id);
            }
        }
    }

    struct TestClient {
        client: Client,
        _plugins: PluginTestGuard,
    }

    impl Deref for TestClient {
        type Target = Client;

        fn deref(&self) -> &Self::Target {
            &self.client
        }
    }

    fn client() -> TestClient {
        let plugin_guard = PluginTestGuard::new();
        let plugin_host = plugin_guard.host();
        let main_config = test_config();

        let rocket_config = ApiStartUp::prepareRocketConfig();
        let plugin_path = ApplicationConfig::plugin_root_dir();

        plugin_host
            .load_plugins_with_policy(&plugin_path, PluginLoadPolicy::optional_all())
            .expect("Plugin catalog should be loaded for tests");

        let catalog = plugin_host.plugin_catalog();
        let base_url_extension = main_config.baseUrlExtension
            .clone()
            .unwrap_or_else(|| "/".to_owned());

        let routes = ApiStartUp::prepareRocketRoutes(&catalog, &base_url_extension);
        let user_service = Infrastructure::UserIdentity::build_service_with_host(
            Arc::clone(&plugin_host)
        );
        let app_state = AppState::from_shared_config_with_plugin_host(
            Arc::new(main_config),
            user_service,
            plugin_host,
            "BackendSrv test-version\n".to_owned()
        );
        let rocket = ApiStartUp::preapreRocketRestApi(
            false,
            rocket_config,
            routes.unwrap(),
            app_state
        );
        TestClient {
            client: Client::tracked(rocket).expect("Rocket test client should be created"),
            _plugins: plugin_guard,
        }
    }

    fn dispatch<'c>(client: &'c Client, endpoint: &EndpointCase) -> LocalResponse<'c> {
        match endpoint.method {
            HttpMethod::Get => client.get(endpoint.uri).dispatch(),
            HttpMethod::Post =>
                client
                    .post(endpoint.uri)
                    .header(ContentType::JSON)
                    .body(endpoint.body.unwrap_or("{}"))
                    .dispatch(),
        }
    }

    fn protected_endpoint_cases() -> Vec<EndpointCase> {
        let process_body =
            r#"{
            "is_new": true,
            "process_value_id": "",
            "patient_id": "",
            "process_id": "",
            "process_form": {
                "form_name": "unit-test-form",
                "form_position": 0,
                "created_at": null
            }
        }"#;

        let recursive_process_body =
            r#"{
            "is_new": true,
            "process_value_id": "",
            "patient_id": "",
            "process_id": "",
            "child_form": {
                "form_name": "unit-test-form",
                "form_position": 0,
                "created_at": null
            }
        }"#;

        let patient_body =
            r#"{
            "is_new": true,
            "patient_core": {
                "id": null,
                "first_name": "Unit",
                "last_name": "Test",
                "primary_hospital_id": "TEST",
                "date_of_birth": null,
                "sex": "u"
            }
        }"#;

        vec![
            EndpointCase { method: HttpMethod::Get, uri: "/getlogout", body: None },
            EndpointCase { method: HttpMethod::Get, uri: "/getLogoutUrl", body: None },
            EndpointCase { method: HttpMethod::Get, uri: "/pluginCatalog", body: None },
            EndpointCase { method: HttpMethod::Get, uri: "/isAuthenticated", body: None },

            EndpointCase {
                method: HttpMethod::Get,
                uri: "/getTableRowCount?query=table%3Dpatients",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/getPatientList?query=table%3Dpatients",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/getProcessListById?query=template%3Dfalse%26pid%3D123",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/getProcessById?query=template%3Dfalse%26pid%3D123",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/getFormById?query=template%3Dfalse%26pid%3D123%26fid%3D456",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/getRecursiveFormById?query=pid%3D123%26fid%3D456%26pfvid%3D789",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/getFieldExtension?query=formid%3D1%26fieldid%3D2%26optionnames%3Dvalue",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/getViewByProcessIdRowCount?query=table%3Dpatients%26pid%3D123",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/getViewByProcessId?query=table%3Dpatients%26pid%3D123",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/getTableRowCountTest?testparams=table%3Dpatients",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/getPatientListTest?testparams=table%3Dpatients",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/getProcessListByIdTest?testparams=template%3Dfalse%26pid%3D123",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/getProcessByIdTest?testparams=template%3Dfalse%26pid%3D123",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/getFormByIdTest?testparams=template%3Dfalse%26pid%3D123%26fid%3D456",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/getRecursiveFormByIdTest?testparams=pid%3D123%26fid%3D456%26pfvid%3D789",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/getFieldExtensionTest?testparams=formid%3D1%26fieldid%3D2%26optionnames%3Dvalue",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/getViewByProcessIdRowCountTest?testparams=table%3Dpatients%26pid%3D123",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/getViewByProcessIdTest?testparams=table%3Dpatients%26pid%3D123",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Post,
                uri: "/persistLogFromUi",
                body: Some(
                    r#"{"logObject":null,"logLevel":"Info","element":null,"action":null,"message":"unit test"}"#
                ),
            },
            EndpointCase {
                method: HttpMethod::Post,
                uri: "/persistProcessTemplate",
                body: Some(r#"{}"#),
            },
            EndpointCase {
                method: HttpMethod::Post,
                uri: "/persistProcessForm",
                body: Some(process_body),
            },
            EndpointCase {
                method: HttpMethod::Post,
                uri: "/persistRecursiveProcessForm",
                body: Some(recursive_process_body),
            },
            EndpointCase {
                method: HttpMethod::Post,
                uri: "/persistPatient",
                body: Some(patient_body),
            }
        ]
    }

    #[test]
    fn all_protected_endpoints_fail_closed_without_session_cookie() {
        let client = client();

        for endpoint in protected_endpoint_cases() {
            let response = dispatch(&client, &endpoint);

            let status = response.status();
            println!("Status: {:?}", status);
            assert!(
                status == Status::Unauthorized ||
                    status == Status::Forbidden ||
                    status == Status::BadRequest ||
                    status == Status::NotFound,
                "{} should reject unauthenticated requests before reaching domain handlers",
                endpoint.uri
            );
        }
    }

    #[test]
    fn event_stream_route_is_registered_and_requires_authentication() {
        let client = client();
        let response = client.get("/events").dispatch();

        assert_eq!(response.status(), Status::Unauthorized);
    }

    #[test]
    fn public_login_url_endpoint_returns_backend_login_route() {
        let client = client();
        let response = client.get("/getLoginUrl").dispatch();

        assert_eq!(response.status(), Status::Ok);
        let body = response.into_string().unwrap_or_default();
        let login_route = serde_json
            ::from_str::<String>(&body)
            .expect("getLoginUrl should return a JSON string");

        assert_eq!(
            login_route.contains("/login"),
            true,
            "getLoginUrl should return a route that is mounted by Rocket"
        );
    }

    #[cfg(not(all(feature = "component-test-auth", debug_assertions)))]
    #[test]
    fn login_endpoint_redirects_to_keycloak_authorization_endpoint() {
        let client = client();
        let response = client.get("/login").dispatch();

        assert_eq!(response.status(), Status::SeeOther);
        let location = response.headers().get_one("Location").unwrap_or_default();
        assert!(
            location.starts_with(
                "https://keycloak.localhost/realms/ldap-test/protocol/openid-connect/auth?"
            )
        );
        assert!(location.contains("client_id=ezf-backend"));
        assert!(location.contains("response_type=code"));
        assert!(location.contains("response_mode=query"));
        assert!(location.contains("state="));
    }

    #[test]
    fn redirect_endpoint_rejects_missing_oauth_state_cookie() {
        let client = client();
        let response = client
            .get("/redirect?state=returned-state&code=authorization-code")
            .dispatch();

        assert_eq!(response.status(), Status::Unauthorized);
    }

    #[test]
    fn redirect_endpoint_forwards_keycloak_errors_as_bad_request() {
        let client = client();
        let response = client
            .get("/redirect?error=access_denied&error_description=denied")
            .dispatch();

        assert_eq!(response.status(), Status::BadRequest);
    }

    #[test]
    fn healthz_is_public_and_returns_ok() {
        let client = client();
        let response = client.get("/healthz").dispatch();

        assert_eq!(response.status(), Status::Ok);
        assert_eq!(response.into_string().unwrap_or_default(), "ok");
    }

    #[test]
    fn readyz_never_returns_not_found_and_fails_closed_without_database() {
        let client = client();
        let response = client.get("/readyz").dispatch();

        assert_ne!(response.status(), Status::NotFound);
        assert!(response.status() == Status::Ok || response.status() == Status::ServiceUnavailable);

        let body = response.into_string().unwrap_or_default();
        let payload: serde_json::Value = serde_json
            ::from_str(&body)
            .expect("readyz should return structured JSON");
        assert!(payload["status"].is_string());
        assert!(payload["api_registry"].is_string());
        assert!(payload["active_api_endpoints"].is_array());
        assert!(payload["missing_required_api_endpoints"].is_array());
        assert!(payload["unhealthy_required_api_plugins"].is_array());
        assert!(payload["database"].is_string());
    }

    #[test]
    fn version_endpoint_returns_the_version_injected_by_the_composition_root() {
        let client = client();
        let response = client.get("/version").dispatch();

        assert_eq!(response.status(), Status::Ok);
        assert_eq!(
            response.into_string().unwrap_or_default(),
            "BackendSrv test-version\n"
        );
    }

    #[cfg(not(all(feature = "component-test-auth", debug_assertions)))]
    #[test]
    fn component_test_post_login_is_not_registered_without_the_debug_feature() {
        let client = client();
        let response = client.post("/login").dispatch();
        assert_ne!(response.status(), Status::NoContent);
        assert!(response.headers().get_one("Set-Cookie").is_none());
    }

    #[test]
    fn plugin_catalog_endpoint_requires_authentication() {
        let client = client();
        let response = client.get("/pluginCatalog").dispatch();

        assert_eq!(
            response.status(),
            Status::Unauthorized,
            "pluginCatalog must reject requests without a session cookie"
        );
    }

    #[cfg(all(feature = "component-test-auth", debug_assertions))]
    #[test]
    fn component_test_get_login_cookie_authenticates_is_authenticated_catalog_and_plugin_routes() {
        struct RestoreAutoLogin(Option<std::ffi::OsString>);
        impl Drop for RestoreAutoLogin {
            fn drop(&mut self) {
                unsafe {
                    match self.0.take() {
                        Some(previous) =>
                            std::env::set_var("EZF_COMPONENT_TEST_AUTH_AUTO_LOGIN", previous),
                        None => std::env::remove_var("EZF_COMPONENT_TEST_AUTH_AUTO_LOGIN"),
                    }
                }
            }
        }

        let _env_lock = COMPONENT_AUTH_ENV_LOCK.lock().unwrap_or_else(|poisoned|
            poisoned.into_inner()
        );
        let previous = std::env::var_os("EZF_COMPONENT_TEST_AUTH_AUTO_LOGIN");
        let _restore_flag = RestoreAutoLogin(previous);
        unsafe {
            std::env::set_var("EZF_COMPONENT_TEST_AUTH_AUTO_LOGIN", "1");
        }

        let client = client();
        // This is the exact GET navigation used by the existing frontend. No custom header,
        // POST request, or frontend change is required.
        let response = client.get("/login").dispatch();
        assert_eq!(response.status(), Status::SeeOther);
        assert_eq!(response.headers().get_one("Location"), Some("https://et.localhost/"));
        let set_cookie = response
            .headers()
            .get_one("Set-Cookie")
            .expect("GET /login must set a session cookie")
            .to_owned();
        assert!(set_cookie.starts_with("sid_token="));
        assert!(set_cookie.contains("HttpOnly"));
        assert!(set_cookie.contains("Secure"));
        assert!(set_cookie.contains("SameSite=Lax"));
        assert!(!set_cookie.to_ascii_lowercase().contains("access_token"));
        assert!(!set_cookie.to_ascii_lowercase().contains("refresh_token"));
        assert!(response.into_string().unwrap_or_default().is_empty());

        // Use the cookie pair as the browser does after processing Set-Cookie on the redirect.
        let cookie_pair = set_cookie.split(';').next().unwrap_or_default().to_owned();
        let authenticated = client
            .get("/isAuthenticated")
            .header(Header::new("Cookie", cookie_pair.clone()))
            .dispatch();
        assert_eq!(authenticated.status(), Status::Ok);
        let body: serde_json::Value = serde_json
            ::from_str(&authenticated.into_string().unwrap_or_default())
            .expect("isAuthenticated should return JSON for the test session");
        assert_eq!(body["authenticated"], true);
        assert!(body["user"].as_str().unwrap_or_default().contains("component-test"));

        let catalog = client
            .get("/pluginCatalog")
            .header(Header::new("Cookie", cookie_pair.clone()))
            .dispatch();
        assert_eq!(catalog.status(), Status::Ok);
        assert!(
            serde_json
                ::from_str::<serde_json::Value>(&catalog.into_string().unwrap_or_default())
                .is_ok()
        );

        // A component-test logout must not send the browser to the real identity provider.
        let logout_url = client
            .get("/getLogoutUrl")
            .header(Header::new("Cookie", cookie_pair.clone()))
            .dispatch();
        assert_eq!(logout_url.status(), Status::Ok);
        let logout_url: String = serde_json
            ::from_str(&logout_url.into_string().unwrap_or_default())
            .expect("getLogoutUrl should return a JSON string");
        assert!(!logout_url.to_ascii_lowercase().contains("keycloak"));
        assert!(!logout_url.contains("protocol/openid-connect/logout"));

        // Dynamic plugin route passes through the shared auth/authorization guards. An empty
        // cache may legitimately be 404, but the synthetic session must not be rejected.
        let plugin_response = client
            .get("/getPatientList")
            .header(Header::new("Cookie", cookie_pair))
            .dispatch();
        assert!(
            plugin_response.status() != Status::Unauthorized &&
                plugin_response.status() != Status::Forbidden &&
                plugin_response.status() != Status::PreconditionFailed,
            "component-test sessions must pass the shared authentication/authorization guards"
        );
    }

    #[cfg(all(feature = "component-test-auth", debug_assertions))]
    #[test]
    fn component_test_get_login_requires_explicit_runtime_opt_in() {
        struct RestoreAutoLogin(Option<std::ffi::OsString>);
        impl Drop for RestoreAutoLogin {
            fn drop(&mut self) {
                unsafe {
                    match self.0.take() {
                        Some(previous) =>
                            std::env::set_var("EZF_COMPONENT_TEST_AUTH_AUTO_LOGIN", previous),
                        None => std::env::remove_var("EZF_COMPONENT_TEST_AUTH_AUTO_LOGIN"),
                    }
                }
            }
        }

        let _env_lock = COMPONENT_AUTH_ENV_LOCK.lock().unwrap_or_else(|poisoned|
            poisoned.into_inner()
        );
        let previous = std::env::var_os("EZF_COMPONENT_TEST_AUTH_AUTO_LOGIN");
        let _restore_flag = RestoreAutoLogin(previous);
        unsafe {
            std::env::remove_var("EZF_COMPONENT_TEST_AUTH_AUTO_LOGIN");
        }

        let client = client();
        let response = client.get("/login").dispatch();
        assert_eq!(response.status(), Status::Forbidden);
        assert!(response.headers().get_one("Set-Cookie").is_none());
        assert!(response.headers().get_one("Location").is_none());
    }


    #[test]
    fn each_http_request_receives_a_unique_server_generated_correlation_id() {
        let client = client();

        let first = client.get("/healthz").dispatch();
        assert_eq!(first.status(), Status::Ok);
        let first_id = first
            .headers()
            .get_one("X-Request-ID")
            .expect("response must contain X-Request-ID")
            .to_owned();
        assert!(uuid::Uuid::parse_str(&first_id).is_ok());
        drop(first);

        // The server intentionally ignores caller-supplied IDs and always creates a fresh one.
        let second = client
            .get("/healthz")
            .header(Header::new("X-Request-ID", "client-controlled-id"))
            .dispatch();
        assert_eq!(second.status(), Status::Ok);
        let second_id = second
            .headers()
            .get_one("X-Request-ID")
            .expect("response must contain X-Request-ID")
            .to_owned();

        assert_ne!(first_id, second_id);
        assert_ne!(second_id, "client-controlled-id");
    }

    #[test]
    fn cors_preflight_allows_configured_origin() {
        let client = client();
        let response = client
            .options("/getPatientList")
            .header(Header::new("Origin", "https://et.localhost"))
            .dispatch();

        assert_eq!(response.status(), Status::Ok);
        assert_eq!(
            response.headers().get_one("Access-Control-Allow-Origin"),
            Some("https://et.localhost")
        );
        assert_eq!(response.headers().get_one("Vary"), Some("Origin"));
        assert_eq!(
            response.headers().get_one("Access-Control-Expose-Headers"),
            Some("X-Request-ID")
        );
    }

    #[test]
    fn cors_preflight_rejects_unknown_origin() {
        let client = client();
        let response = client
            .options("/getPatientList")
            .header(Header::new("Origin", "https://evil.example"))
            .dispatch();

        assert_eq!(response.status(), Status::Forbidden);
        assert!(response.headers().get_one("Access-Control-Allow-Origin").is_none());
    }
}
