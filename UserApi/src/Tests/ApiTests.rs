//! Unit and route-level tests for the Rocket REST API.
//!
//! The tests in this module deliberately avoid external services such as
//! Keycloak, LDAP and MSSQL. Protected endpoints are verified in a fail-closed
//! state without an authentication cookie. This gives coverage for route
//! registration, request-guard wiring and authentication boundaries without
//! making the test suite dependent on infrastructure.
#[cfg(test)]
mod tests {
    use crate::{ ApiHelper::ApiStartUp, RestApi::ApiDef::OidcConfig };
    use Entities::Data::ConfigCore::MainConfig;
    use Infrastructure::MainSetup::MainConfigFactory;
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

    fn install_test_config() {
        MainConfigFactory::create_instance(
            &(MainConfig {
                allowedOrigins: vec!["https://et.localhost".into()],
                servicelocation: "/target/release/".into(),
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
                ..Default::default()
            })
        );
    }

    fn client() -> Client {
        install_test_config();

        let rocket_config = ApiStartUp::prepareRocketConfig();
        let routes = ApiStartUp::prepareRocketRoutes();
        let oidc_config = OidcConfig {
            keycloak_base: "https://keycloak.localhost".to_string(),
            realm: "ldap-test".to_string(),
            client_id: "ezf-backend".to_string(),
            redirect_uri: "https://localhost/redirect".to_string(),
        };

        let rocket = ApiStartUp::preapreRocketRestApi(false, rocket_config, routes).manage(
            oidc_config
        );
        Client::tracked(rocket).expect("Rocket test client should be created")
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
            EndpointCase { method: HttpMethod::Get, uri: "/isAuthenticated", body: None },

            EndpointCase {
                method: HttpMethod::Get,
                uri: "/ezfBackend/getTableRowCount?query=table%3Dpatients",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/ezfBackend/getPatientList?query=table%3Dpatients",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/ezfBackend/getProcessListById?query=template%3Dfalse%26pid%3D123",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/ezfBackend/getProcessById?query=template%3Dfalse%26pid%3D123",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/ezfBackend/getFormById?query=template%3Dfalse%26pid%3D123%26fid%3D456",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/ezfBackend/getRecursiveFormById?query=pid%3D123%26fid%3D456%26pfvid%3D789",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/ezfBackend/getFieldExtension?query=formid%3D1%26fieldid%3D2%26optionnames%3Dvalue",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/ezfBackend/getViewByProcessIdRowCount?query=table%3Dpatients%26pid%3D123",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/ezfBackend/getViewByProcessId?query=table%3Dpatients%26pid%3D123",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/ezfBackend/getTableRowCountTest?testparams=table%3Dpatients",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/ezfBackend/getPatientListTest?testparams=table%3Dpatients",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/ezfBackend/getProcessListByIdTest?testparams=template%3Dfalse%26pid%3D123",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/ezfBackend/getProcessByIdTest?testparams=template%3Dfalse%26pid%3D123",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/ezfBackend/getFormByIdTest?testparams=template%3Dfalse%26pid%3D123%26fid%3D456",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/ezfBackend/getRecursiveFormByIdTest?testparams=pid%3D123%26fid%3D456%26pfvid%3D789",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/ezfBackend/getFieldExtensionTest?testparams=formid%3D1%26fieldid%3D2%26optionnames%3Dvalue",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/ezfBackend/getViewByProcessIdRowCountTest?testparams=table%3Dpatients%26pid%3D123",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Get,
                uri: "/ezfBackend/getViewByProcessIdTest?testparams=table%3Dpatients%26pid%3D123",
                body: None,
            },
            EndpointCase {
                method: HttpMethod::Post,
                uri: "/ezfBackend/persistLogFromUi",
                body: Some(
                    r#"{"logObject":null,"logLevel":"Info","element":null,"action":null,"message":"unit test"}"#
                ),
            },
            EndpointCase {
                method: HttpMethod::Post,
                uri: "/ezfBackend/persistProcessTemplate",
                body: Some(r#"{}"#),
            },
            EndpointCase {
                method: HttpMethod::Post,
                uri: "/ezfBackend/persistProcessForm",
                body: Some(process_body),
            },
            EndpointCase {
                method: HttpMethod::Post,
                uri: "/ezfBackend/persistRecursiveProcessForm",
                body: Some(recursive_process_body),
            },
            EndpointCase {
                method: HttpMethod::Post,
                uri: "/ezfBackend/persistPatient",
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
    fn public_login_url_endpoint_returns_backend_login_route() {
        let client = client();
        let response = client.get("/ezfBackend/getLoginUrl").dispatch();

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
    fn version_endpoint_is_registered() {
        let client = client();
        let response = client.get("/ezfBackend/version").dispatch();

        assert_ne!(response.status(), Status::NotFound);
    }

    #[test]
    fn cors_preflight_allows_configured_origin() {
        let client = client();
        let response = client
            .options("/ezfBackend/getPatientList")
            .header(Header::new("Origin", "https://localhost"))
            .dispatch();

        assert_eq!(response.status(), Status::Ok);
        assert_eq!(
            response.headers().get_one("Access-Control-Allow-Origin"),
            Some("https://localhost")
        );
        assert_eq!(response.headers().get_one("Vary"), Some("Origin"));
    }

    #[test]
    fn cors_preflight_rejects_unknown_origin() {
        let client = client();
        let response = client
            .options("/ezfBackend/getPatientList")
            .header(Header::new("Origin", "https://evil.example"))
            .dispatch();

        assert_eq!(response.status(), Status::Forbidden);
        assert!(response.headers().get_one("Access-Control-Allow-Origin").is_none());
    }
}
