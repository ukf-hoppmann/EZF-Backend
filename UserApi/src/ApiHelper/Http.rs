//! Outbound HTTP support used by the UserApi authentication boundary.
//!
//! This module contains only the HTTP functionality that is actually consumed by
//! the OIDC request guards: asynchronous GET/POST requests, raw headers, basic auth,
//! request timeouts and optional client-certificate authentication.

#[allow(non_snake_case)]
pub(crate) mod SecureHttpFactory {
    use http::{ StatusCode, Version };
    use openssl::pkcs12::Pkcs12;
    use openssl::pkey::{ PKey, Private };
    use openssl::stack::Stack;
    use openssl::x509::X509;
    use reqwest::header::{ HeaderName, HeaderValue, AUTHORIZATION, CONTENT_TYPE };
    use reqwest::{ Client, ClientBuilder, Method, RequestBuilder };
    use rocket::tokio::sync::Mutex as AsyncMutex;
    use sha2::{ Digest, Sha256 };
    use std::{ collections::HashMap, path::Path, sync::Arc, time::{ Duration, Instant } };

    use super::SecureHttpResponse;

    const DEFAULT_CONNECT_TIMEOUT_SECS: f64 = 10.0;
    const DEFAULT_REQUEST_TIMEOUT_SECS: f64 = 60.0;

    /// A reusable cache of `reqwest::Client`s keyed by their effective TLS, client-certificate,
    /// and timeout configuration. A client built with relaxed certificate checks or a client
    /// identity must never be reused for a different security profile.
    #[derive(Clone, Default)]
    pub(crate) struct ReusableHttpClientPool {
        clients: Arc<AsyncMutex<HashMap<HttpClientKey, Client>>>,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Hash)]
    struct HttpClientKey {
        accept_invalid_tls: bool,
        bypass_proxy: bool,
        connect_timeout_nanos: Option<u128>,
        request_timeout_nanos: Option<u128>,
        identity_path: Option<String>,
        // Never keep the passphrase itself in the map key. The fingerprint is only used to avoid
        // crossing client-certificate profiles when a caller configures different identities.
        identity_passphrase_fingerprint: Option<[u8; 32]>,
    }

    impl HttpClientKey {
        fn new(
            path: &str,
            issecured: bool,
            phrase: &str,
            selfsignedcert: bool,
            connect_timeout: Option<Duration>,
            request_timeout: Option<Duration>,
            bypass_proxy: bool
        ) -> Self {
            let uses_identity = issecured && !phrase.is_empty();
            let identity_path = uses_identity.then(|| path.to_owned());
            let identity_passphrase_fingerprint = uses_identity.then(|| {
                let digest = Sha256::digest(phrase.as_bytes());
                let mut fingerprint = [0_u8; 32];
                fingerprint.copy_from_slice(&digest);
                fingerprint
            });

            Self {
                accept_invalid_tls: selfsignedcert,
                bypass_proxy,
                connect_timeout_nanos: connect_timeout.map(|value| value.as_nanos()),
                request_timeout_nanos: request_timeout.map(|value| value.as_nanos()),
                identity_path,
                identity_passphrase_fingerprint,
            }
        }
    }

    pub(crate) struct ReusableClientLease {
        pub(crate) client: Client,
        /// Time spent constructing a new client; zero when a cached client is reused.
        pub(crate) client_build_us: u128,
        /// Time spent waiting for/accessing the cache, excluding client construction.
        pub(crate) client_acquire_us: u128,
    }

    impl ReusableHttpClientPool {
        /// Return a client for this exact security profile. `reuse=false` is intentionally
        /// available for controlled A/B performance runs; production defaults to reuse.
        pub(crate) async fn acquire(
            &self,
            path: &str,
            issecured: bool,
            phrase: &str,
            selfsignedcert: bool,
            connect_timeout: Option<Duration>,
            request_timeout: Option<Duration>,
            reuse: bool,
            bypass_proxy: bool
        ) -> Result<ReusableClientLease, String> {
            let acquire_started = Instant::now();
            let key = HttpClientKey::new(
                path,
                issecured,
                phrase,
                selfsignedcert,
                connect_timeout,
                request_timeout,
                bypass_proxy
            );

            if !reuse {
                let client_acquire_us = acquire_started.elapsed().as_micros();
                let client_build_started = Instant::now();
                let client = build_client(
                    path,
                    issecured,
                    phrase,
                    selfsignedcert,
                    connect_timeout,
                    request_timeout,
                    bypass_proxy
                ).await?;
                return Ok(ReusableClientLease {
                    client,
                    client_build_us: client_build_started.elapsed().as_micros(),
                    client_acquire_us,
                });
            }

            // Keep the lock through first construction so concurrent cold-start requests do not
            // all build identical clients at once. The lock is not held during HTTP requests.
            let mut clients = self.clients.lock().await;
            if let Some(client) = clients.get(&key) {
                return Ok(ReusableClientLease {
                    client: client.clone(),
                    client_build_us: 0,
                    client_acquire_us: acquire_started.elapsed().as_micros(),
                });
            }

            let client_acquire_us = acquire_started.elapsed().as_micros();
            let client_build_started = Instant::now();
            let client = build_client(
                path,
                issecured,
                phrase,
                selfsignedcert,
                connect_timeout,
                request_timeout,
                bypass_proxy
            ).await?;
            let client_build_us = client_build_started.elapsed().as_micros();
            clients.insert(key, client.clone());

            Ok(ReusableClientLease {
                client,
                client_build_us,
                client_acquire_us,
            })
        }

        #[cfg(test)]
        fn cached_client_count(&self) -> usize {
            self.clients
                .try_lock()
                .map(|clients| clients.len())
                .unwrap_or(usize::MAX)
        }
    }

    pub async fn Get(
        path: &str,
        endpoint: &str,
        issecured: bool,
        auth_header: &str,
        header: &str,
        auth: &str,
        phrase: &'static str,
        selfsignedcert: bool
    ) -> Result<SecureHttpResponse, String> {
        execute_request(
            Method::GET,
            path,
            endpoint,
            None,
            issecured,
            auth_header,
            header,
            None,
            auth,
            phrase,
            selfsignedcert
        ).await
    }

    pub async fn Post(
        path: &str,
        endpoint: &str,
        url_encoded_data: &[String],
        issecured: bool,
        auth_header: &str,
        header: &str,
        timeout: &str,
        auth: &str,
        phrase: &'static str,
        selfsignedcert: bool
    ) -> Result<SecureHttpResponse, String> {
        execute_request(
            Method::POST,
            path,
            endpoint,
            Some(url_encoded_data),
            issecured,
            auth_header,
            header,
            Some(timeout),
            auth,
            phrase,
            selfsignedcert
        ).await
    }

    async fn execute_request(
        method: Method,
        path: &str,
        endpoint: &str,
        url_encoded_data: Option<&[String]>,
        issecured: bool,
        auth_header: &str,
        header: &str,
        timeout: Option<&str>,
        auth: &str,
        phrase: &str,
        selfsignedcert: bool
    ) -> Result<SecureHttpResponse, String> {
        if tokio::runtime::Handle::try_current().is_err() {
            log_http_error(
                "Tokio runtime missing",
                "Secure HTTP GET/POST must be awaited inside a Tokio runtime."
            );
            return Err("Tokio runtime missing".to_string());
        }

        let connect_timeout = match parse_connect_timeout(timeout) {
            Ok(value) => value,
            Err(error) => {
                log_http_error("Invalid HTTP connect timeout", &error);
                return Err(error);
            }
        };

        let request_timeout = match parse_request_timeout(connect_timeout) {
            Ok(value) => value,
            Err(error) => {
                log_http_error("Invalid HTTP request timeout", &error);
                return Err(error);
            }
        };

        let client = match
            build_client(
                path,
                issecured,
                phrase,
                selfsignedcert,
                connect_timeout,
                request_timeout,
                endpoint_uses_loopback(endpoint)
            ).await
        {
            Ok(client) => client,
            Err(error) => {
                log_http_error("Failed to build HTTP client", &error);
                return Err(error);
            }
        };

        let mut request = client.request(method.clone(), endpoint);

        request = apply_basic_auth(request, auth);

        request = match apply_raw_header(request, header) {
            Ok(request) => request,
            Err(error) => {
                log_http_error("Invalid HTTP header", &error);
                return Err(error);
            }
        };

        request = match apply_raw_header(request, auth_header) {
            Ok(request) => request,
            Err(error) => {
                log_http_error("Invalid HTTP authorization header", &error);
                return Err(error);
            }
        };

        if method == Method::POST {
            let encoded_body = match
                encode_data_urlencode(url_encoded_data.unwrap_or_default()).await
            {
                Ok(value) => value,
                Err(error) => {
                    log_http_error("Failed to encode POST body", &error);
                    return Err(error);
                }
            };

            if
                !contains_header(header, "content-type") &&
                !contains_header(auth_header, "content-type")
            {
                request = request.header(CONTENT_TYPE, "application/x-www-form-urlencoded");
            }

            request = request.body(encoded_body);
        }

        let response = match request.send().await {
            Ok(response) => response,
            Err(error) => {
                log_http_error("HTTP request failed", &error.to_string());
                return Err(error.to_string());
            }
        };

        let status = response.status();
        let version = response.version();
        let headers = response.headers().clone();

        let body_bytes = match response.bytes().await {
            Ok(bytes) => bytes,
            Err(error) => {
                log_http_error("Failed to read HTTP response body", &error.to_string());
                return Err(error.to_string());
            }
        };

        let body = match String::from_utf8(body_bytes.to_vec()) {
            Ok(value) => value,
            Err(error) => {
                log_http_error("HTTP response body is not valid UTF-8", &error.to_string());
                return Err(error.to_string());
            }
        };

        Ok(build_response(status, version, &headers, &body))
    }

    /// True only for local loopback endpoints. This avoids accidentally routing local test or
    /// same-host OIDC endpoints through an environment-configured HTTP proxy.
    pub(crate) fn endpoint_uses_loopback(endpoint: &str) -> bool {
        let Ok(url) = reqwest::Url::parse(endpoint) else {
            return false;
        };
        let Some(host) = url.host_str() else {
            return false;
        };
        let host = host.trim_start_matches('[').trim_end_matches(']');
        if
            host.eq_ignore_ascii_case("localhost") ||
            host.to_ascii_lowercase().ends_with(".localhost")
        {
            return true;
        }
        host.parse::<std::net::IpAddr>()
            .map(|address| address.is_loopback())
            .unwrap_or(false)
    }

    async fn build_client(
        path: &str,
        issecured: bool,
        phrase: &str,
        selfsignedcert: bool,
        connect_timeout: Option<Duration>,
        request_timeout: Option<Duration>,
        bypass_proxy: bool
    ) -> Result<Client, String> {
        let mut builder = ClientBuilder::new().redirect(reqwest::redirect::Policy::none());

        // Local OIDC/test endpoints must be reached directly, even when the invoking shell or CI
        // environment defines HTTP(S)_PROXY without a matching NO_PROXY entry. Do not disable
        // proxies for non-loopback production endpoints.
        if bypass_proxy {
            builder = builder.no_proxy();
        }

        if let Some(timeout) = connect_timeout {
            builder = builder.connect_timeout(timeout);
        }

        if let Some(timeout) = request_timeout {
            builder = builder.timeout(timeout);
        }

        if selfsignedcert {
            builder = builder
                .danger_accept_invalid_certs(true)
                .danger_accept_invalid_hostnames(true);
        }

        if issecured && !phrase.is_empty() {
            let identity = load_client_identity(path, phrase).await?;
            builder = builder.identity(identity);
        }

        builder.build().map_err(|error| error.to_string())
    }

    async fn load_client_identity(path: &str, phrase: &str) -> Result<reqwest::Identity, String> {
        let key_path = Path::new(path).join("key.pem");
        let cert_path = Path::new(path).join("cert.pem");

        let key_pem = tokio::fs
            ::read(&key_path).await
            .map_err(|error| format!("failed to read '{}': {}", key_path.display(), error))?;
        let cert_pem = tokio::fs
            ::read(&cert_path).await
            .map_err(|error| format!("failed to read '{}': {}", cert_path.display(), error))?;

        let private_key = load_private_key(&key_pem, phrase)?;
        let certificates = X509::stack_from_pem(&cert_pem).map_err(|error|
            format!("failed to parse client certificate PEM: {}", error)
        )?;

        let Some(certificate) = certificates.first() else {
            return Err("client certificate PEM does not contain a certificate".to_string());
        };

        let mut builder = Pkcs12::builder();
        builder.name("client");
        builder.pkey(&private_key);
        builder.cert(certificate);

        if certificates.len() > 1 {
            let mut chain = Stack::new().map_err(|error| error.to_string())?;
            for certificate in certificates.iter().skip(1) {
                chain.push(certificate.to_owned()).map_err(|error| error.to_string())?;
            }
            builder.ca(chain);
        }

        let pkcs12 = builder
            .build2(phrase)
            .map_err(|error| format!("failed to create client identity: {}", error))?;
        let der = pkcs12
            .to_der()
            .map_err(|error| format!("failed to serialize client identity: {}", error))?;

        reqwest::Identity
            ::from_pkcs12_der(&der, phrase)
            .map_err(|error| format!("failed to load client identity: {}", error))
    }

    fn load_private_key(key_pem: &[u8], phrase: &str) -> Result<PKey<Private>, String> {
        PKey::private_key_from_pem_passphrase(key_pem, phrase.as_bytes())
            .or_else(|_| PKey::private_key_from_pem(key_pem))
            .map_err(|error| format!("failed to parse client private key PEM: {}", error))
    }

    pub(crate) fn parse_connect_timeout(timeout: Option<&str>) -> Result<Option<Duration>, String> {
        let Some(timeout) = timeout else {
            return Ok(Some(Duration::from_secs_f64(DEFAULT_CONNECT_TIMEOUT_SECS)));
        };

        let timeout = timeout.trim();
        if timeout.is_empty() {
            return Ok(Some(Duration::from_secs_f64(DEFAULT_CONNECT_TIMEOUT_SECS)));
        }

        let seconds = timeout
            .parse::<f64>()
            .map_err(|error|
                format!("'{}' is not a valid timeout in seconds: {}", timeout, error)
            )?;

        if !seconds.is_finite() || seconds < 0.0 {
            return Err(format!("'{}' is not a valid positive timeout", timeout));
        }

        if seconds == 0.0 {
            return Ok(None);
        }

        Ok(Some(Duration::from_secs_f64(seconds)))
    }

    pub(crate) fn parse_request_timeout(
        connect_timeout: Option<Duration>
    ) -> Result<Option<Duration>, String> {
        let env_timeout = std::env::var("SECURE_HTTP_REQUEST_TIMEOUT_SECS").ok();
        let seconds = match env_timeout.as_deref().map(str::trim) {
            Some("") | None => DEFAULT_REQUEST_TIMEOUT_SECS,
            Some("0") => {
                return Ok(None);
            }
            Some(value) =>
                value
                    .parse::<f64>()
                    .map_err(|error| {
                        format!(
                            "SECURE_HTTP_REQUEST_TIMEOUT_SECS='{}' is not a valid timeout in seconds: {}",
                            value,
                            error
                        )
                    })?,
        };

        if !seconds.is_finite() || seconds < 0.0 {
            return Err(
                format!("SECURE_HTTP_REQUEST_TIMEOUT_SECS='{}' is not a valid positive timeout", seconds)
            );
        }

        let default_timeout = Duration::from_secs_f64(seconds);
        let timeout = match connect_timeout {
            Some(connect_timeout) if connect_timeout > default_timeout => connect_timeout,
            _ => default_timeout,
        };

        Ok(Some(timeout))
    }

    fn apply_basic_auth(request: RequestBuilder, auth: &str) -> RequestBuilder {
        if auth.is_empty() {
            return request;
        }

        match auth.split_once(':') {
            Some((user, password)) =>
                request.basic_auth(user.to_string(), Some(password.to_string())),
            None => request.basic_auth(auth.to_string(), Option::<String>::None),
        }
    }

    fn apply_raw_header(
        request: RequestBuilder,
        raw_header: &str
    ) -> Result<RequestBuilder, String> {
        let raw_header = raw_header.trim();
        if raw_header.is_empty() {
            return Ok(request);
        }

        let Some((name, value)) = raw_header.split_once(':') else {
            return Err(format!("header '{}' must use 'Name: Value' syntax", raw_header));
        };

        let header_name = HeaderName::from_bytes(name.trim().as_bytes()).map_err(|error|
            format!("invalid header name '{}': {}", name.trim(), error)
        )?;
        let mut header_value = HeaderValue::from_str(value.trim()).map_err(|error|
            format!("invalid header value for '{}': {}", name.trim(), error)
        )?;

        if header_name == AUTHORIZATION {
            header_value.set_sensitive(true);
        }

        Ok(request.header(header_name, header_value))
    }

    fn contains_header(raw_header: &str, expected_name: &str) -> bool {
        raw_header
            .split_once(':')
            .map(|(name, _)| name.trim().eq_ignore_ascii_case(expected_name))
            .unwrap_or(false)
    }

    async fn encode_data_urlencode(items: &[String]) -> Result<String, String> {
        let mut encoded_items = Vec::with_capacity(items.len());

        for item in items {
            encoded_items.push(encode_single_data_urlencode(item).await?);
        }

        Ok(encoded_items.join("&"))
    }

    async fn encode_single_data_urlencode(item: &str) -> Result<String, String> {
        if let Some(file_name) = item.strip_prefix('@') {
            let content = tokio::fs
                ::read(file_name).await
                .map_err(|error|
                    format!("failed to read POST data file '{}': {}", file_name, error)
                )?;
            return Ok(encode_component(&content));
        }

        if let Some((name, value)) = item.split_once('=') {
            let encoded_value = encode_component(value.as_bytes());
            if name.is_empty() {
                return Ok(encoded_value);
            }
            return Ok(format!("{}={}", name, encoded_value));
        }

        if let Some((name, file_name)) = item.split_once('@') {
            if !name.is_empty() && !file_name.is_empty() {
                let content = tokio::fs
                    ::read(file_name).await
                    .map_err(|error|
                        format!("failed to read POST data file '{}': {}", file_name, error)
                    )?;
                return Ok(format!("{}={}", name, encode_component(&content)));
            }
        }

        Ok(encode_component(item.as_bytes()))
    }

    fn encode_component(bytes: &[u8]) -> String {
        form_urlencoded::byte_serialize(bytes).collect()
    }

    fn build_response(
        status: reqwest::StatusCode,
        version: Version,
        headers: &reqwest::header::HeaderMap,
        body: &str
    ) -> SecureHttpResponse {
        let http_status_code = StatusCode::from_u16(status.as_u16()).unwrap_or(
            StatusCode::NOT_FOUND
        );
        let result_line = format!(
            "{} {} {}",
            version_to_http_text(version),
            status.as_u16(),
            status.canonical_reason().unwrap_or("")
        )
            .trim_end()
            .to_string();

        let mut header = String::new();
        header.push_str(&result_line);
        header.push_str("\r\n");

        for (name, value) in headers {
            header.push_str(name.as_str());
            header.push_str(": ");
            header.push_str(&String::from_utf8_lossy(value.as_bytes()));
            header.push_str("\r\n");
        }

        let mut response = SecureHttpResponse::new();
        response.result = body.to_string();
        response.header = header.trim_end_matches(['\r', '\n']).to_string();
        response.httpresultline = result_line;
        response.httpstatuscode = http_status_code;
        response.issuccessstatuscode = http_status_code.is_success();
        response
    }

    fn version_to_http_text(version: Version) -> &'static str {
        match version {
            Version::HTTP_09 => "HTTP/0.9",
            Version::HTTP_10 => "HTTP/1.0",
            Version::HTTP_11 => "HTTP/1.1",
            Version::HTTP_2 => "HTTP/2.0",
            Version::HTTP_3 => "HTTP/3.0",
            _ => "HTTP/1.1",
        }
    }

    fn log_http_error(message: &'static str, detail: &str) {
        log::error!(target: crate::LOGGER_TARGET, "{}: {}", message, detail);
    }

    #[cfg(test)]
    mod reusable_client_tests {
        use super::*;

        #[test]
        fn client_key_separates_tls_and_client_certificate_profiles() {
            let connect_timeout = Some(Duration::from_secs(10));
            let request_timeout = Some(Duration::from_secs(60));

            let strict_tls = HttpClientKey::new(
                "/unused",
                false,
                "",
                false,
                connect_timeout,
                request_timeout,
                false
            );
            let relaxed_tls = HttpClientKey::new(
                "/unused",
                false,
                "",
                true,
                connect_timeout,
                request_timeout,
                false
            );
            assert_ne!(strict_tls, relaxed_tls);

            let certificate_a = HttpClientKey::new(
                "/cert-a",
                true,
                "phrase-a",
                false,
                connect_timeout,
                request_timeout,
                false
            );
            let certificate_b_path = HttpClientKey::new(
                "/cert-b",
                true,
                "phrase-a",
                false,
                connect_timeout,
                request_timeout,
                false
            );
            let certificate_b_phrase = HttpClientKey::new(
                "/cert-a",
                true,
                "phrase-b",
                false,
                connect_timeout,
                request_timeout,
                false
            );
            assert_ne!(certificate_a, certificate_b_path);
            assert_ne!(certificate_a, certificate_b_phrase);

            // Paths/passphrases that are irrelevant because no client identity is configured do
            // not fragment the cache into needless duplicate clients.
            let no_identity_a = HttpClientKey::new(
                "/ignored-a",
                false,
                "",
                false,
                connect_timeout,
                request_timeout,
                false
            );
            let no_identity_b = HttpClientKey::new(
                "/ignored-b",
                false,
                "",
                false,
                connect_timeout,
                request_timeout,
                false
            );
            assert_eq!(no_identity_a, no_identity_b);

            // Proxy behavior is part of the client security profile: a loopback connection must
            // never reuse a client configured to inherit external proxy settings.
            let direct_loopback = HttpClientKey::new(
                "/ignored-a",
                false,
                "",
                false,
                connect_timeout,
                request_timeout,
                true
            );
            assert_ne!(no_identity_a, direct_loopback);
        }

        #[test]
        fn loopback_endpoint_detection_is_exact_and_case_insensitive() {
            assert!(endpoint_uses_loopback("http://127.0.0.1:43121/userinfo"));
            assert!(endpoint_uses_loopback("http://[::1]:43121/userinfo"));
            assert!(endpoint_uses_loopback("http://LOCALHOST:43121/userinfo"));
            assert!(!endpoint_uses_loopback("https://id.example.org/userinfo"));
            assert!(!endpoint_uses_loopback("not a url"));
        }

        #[rocket::async_test]
        async fn reusable_client_pool_reuses_same_profile_and_keeps_tls_profiles_separate() {
            let pool = ReusableHttpClientPool::default();
            let connect_timeout = Some(Duration::from_secs(2));
            let request_timeout = Some(Duration::from_secs(5));

            let first = pool
                .acquire("", false, "", false, connect_timeout, request_timeout, true, false).await
                .expect("first client should build");
            assert_eq!(pool.cached_client_count(), 1);

            let second = pool
                .acquire("", false, "", false, connect_timeout, request_timeout, true, false).await
                .expect("same profile should reuse cached client");
            assert_eq!(second.client_build_us, 0);
            assert_eq!(pool.cached_client_count(), 1);

            let relaxed_tls = pool
                .acquire("", false, "", true, connect_timeout, request_timeout, true, false).await
                .expect("different TLS profile should build its own client");
            assert_eq!(pool.cached_client_count(), 2);

            let relaxed_tls_reuse = pool
                .acquire("", false, "", true, connect_timeout, request_timeout, true, false).await
                .expect("relaxed TLS profile should reuse its own client");
            assert_eq!(relaxed_tls_reuse.client_build_us, 0);
            assert_eq!(pool.cached_client_count(), 2);

            // Keep the handles live through the assertions; both lease clients are independent
            // clones of their respective cached profile.
            let _ = (first.client, second.client, relaxed_tls.client, relaxed_tls_reuse.client);
        }
    }
}

use http::StatusCode;

#[derive(Debug, Clone)]
pub(crate) struct SecureHttpResponse {
    pub(crate) result: String,
    pub(crate) header: String,
    pub(crate) httpresultline: String,
    pub(crate) httpstatuscode: StatusCode,
    pub(crate) issuccessstatuscode: bool,
}

impl SecureHttpResponse {
    fn new() -> Self {
        Self {
            result: String::new(),
            header: String::new(),
            httpresultline: String::new(),
            httpstatuscode: StatusCode::NOT_FOUND,
            issuccessstatuscode: false,
        }
    }
}

pub(crate) const JSON_HEADER: &str = "Content-Type: application/json";
pub(crate) const FORM_HEADER: &str = "Content-Type: application/x-www-form-urlencoded";
pub(crate) const AUTHORIZATION_BASIC_HEADER: &str = "Authorization: Basic {}";
pub(crate) const AUTHORIZATION_BEARER_HEADER: &str = "Authorization: Bearer {}";
