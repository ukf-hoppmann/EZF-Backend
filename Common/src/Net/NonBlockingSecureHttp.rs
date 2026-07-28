/// Factory-style HTTP helper module for issuing secure/non-secure GET and POST requests
/// with optional mTLS identity loading, proxy support, configurable timeouts, and
/// synchronous wrappers for non-async callers.
///
/// # Overview
/// This module centralizes outbound HTTP behavior and converts responses into
/// `SecureHttpResponse`.
///
/// It supports:
/// - `GET` and `POST` requests
/// - Optional Basic authentication (`user:password` or `user`)
/// - Optional custom headers in `"Name: Value"` format
/// - URL-encoded POST body construction from inline values and file references
/// - Optional proxy routing
/// - Optional acceptance of invalid/self-signed TLS certificates
/// - Optional client certificate authentication (PEM key/cert converted to PKCS#12)
/// - Runtime-safe async and sync entry points
///
/// # TLS / Client Identity
/// When `issecured` is `true` and `phrase` is not empty, the client identity is loaded from:
/// - `{path}/key.pem`
/// - `{path}/cert.pem`
///
/// The private key is parsed as passphrase-protected PEM first, then plain PEM as fallback.
///
/// # Timeout behavior
/// - Connect timeout:
///   - For `Post`, parsed from the `timeout` argument (seconds, `0` disables).
///   - For `Get`, defaults to `DEFAULT_CONNECT_TIMEOUT_SECS`.
/// - Request timeout:
///   - Read from `SECURE_HTTP_REQUEST_TIMEOUT_SECS`.
///   - Empty/unset -> `DEFAULT_REQUEST_TIMEOUT_SECS`.
///   - `"0"` disables request timeout.
///   - Ensured to be at least connect timeout when both are enabled.
///
/// # Header behavior
/// - `header` and `auth_header` must be in `"Name: Value"` format.
/// - `Authorization` values are marked sensitive.
/// - For POST, `Content-Type: application/x-www-form-urlencoded` is injected unless
///   explicitly present in either raw header argument.
///
/// # URL-encoded POST input format
/// Each item in `url_encoded_data` may be:
/// - `"name=value"`: value is URL-encoded
/// - `"@file"`: entire file content URL-encoded as a standalone segment
/// - `"name@file"`: file content URL-encoded and emitted as `name=<encoded>`
/// - any other text: URL-encoded as-is
///
/// # Runtime rules
/// - `Get`/`Post` require an active Tokio runtime and return `None` if missing.
/// - `GetWithTokioRuntime`/`PostWithTokioRuntime` create a current-thread Tokio runtime,
///   and return `None` if called from within an already-running Tokio runtime.
///
/// # Return value
/// All public request methods return `Option<SecureHttpResponse>`:
/// - `Some(...)` on success
/// - `None` on validation/runtime/network/parsing errors (with error logging)
///
/// # Public API
/// - `Get(...)`
///   - Async GET request entry point.
/// - `Post(...)`
///   - Async POST request entry point with URL-encoded body support.
/// - `GetWithTokioRuntime(...)`
///   - Synchronous wrapper for `Get(...)`.
/// - `PostWithTokioRuntime(...)`
///   - Synchronous wrapper for `Post(...)`.
#[allow(non_snake_case)]
pub mod SecureHttpFactory {
    use http::{ StatusCode, Version };
    use openssl::pkcs12::Pkcs12;
    use openssl::pkey::{ PKey, Private };
    use openssl::stack::Stack;
    use openssl::x509::X509;
    use reqwest::header::{ HeaderName, HeaderValue, AUTHORIZATION, CONTENT_TYPE };
    use reqwest::{ Client, ClientBuilder, Method, RequestBuilder };
    use std::future::Future;
    use std::path::Path;
    use std::time::Duration;

    use crate::Net::{ Proxy, SecureHttpResponse };

    const DEFAULT_CONNECT_TIMEOUT_SECS: f64 = 10.0;
    const DEFAULT_REQUEST_TIMEOUT_SECS: f64 = 60.0;

    pub async fn Get(
        path: &str,
        endpoint: &str,
        issecured: bool,
        auth_header: &str,
        header: &str,
        auth: &str,
        phrase: &'static str,
        selfsignedcert: bool,
        proxy: Option<&Proxy>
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
            selfsignedcert,
            proxy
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
        selfsignedcert: bool,
        proxy: Option<&Proxy>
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
            selfsignedcert,
            proxy
        ).await
    }

    pub fn GetWithTokioRuntime(
        path: &str,
        endpoint: &str,
        issecured: bool,
        auth_header: &str,
        header: &str,
        auth: &str,
        phrase: &'static str,
        selfsignedcert: bool,
        proxy: Option<&Proxy>
    ) -> Result<SecureHttpResponse, String> {
        run_with_tokio_runtime(
            Get(path, endpoint, issecured, auth_header, header, auth, phrase, selfsignedcert, proxy)
        )
    }

    pub fn PostWithTokioRuntime(
        path: &str,
        endpoint: &str,
        url_encoded_data: &[String],
        issecured: bool,
        auth_header: &str,
        header: &str,
        timeout: &str,
        auth: &str,
        phrase: &'static str,
        selfsignedcert: bool,
        proxy: Option<&Proxy>
    ) -> Result<SecureHttpResponse, String> {
        run_with_tokio_runtime(
            Post(
                path,
                endpoint,
                url_encoded_data,
                issecured,
                auth_header,
                header,
                timeout,
                auth,
                phrase,
                selfsignedcert,
                proxy
            )
        )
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
        selfsignedcert: bool,
        proxy: Option<&Proxy>
    ) -> Result<SecureHttpResponse, String> {
        if tokio::runtime::Handle::try_current().is_err() {
            log_http_error(
                "Tokio runtime missing",
                "SecureHttpTokio::Get/Post must be awaited inside a Tokio runtime. Use GetWithTokioRuntime/PostWithTokioRuntime for synchronous callers."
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
                proxy,
                connect_timeout,
                request_timeout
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

    async fn build_client(
        path: &str,
        issecured: bool,
        phrase: &str,
        selfsignedcert: bool,
        proxy: Option<&Proxy>,
        connect_timeout: Option<Duration>,
        request_timeout: Option<Duration>
    ) -> Result<Client, String> {
        let mut builder = ClientBuilder::new().redirect(reqwest::redirect::Policy::none());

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

        if let Some(proxy_ref) = proxy {
            let proxy = reqwest::Proxy
                ::all(&proxy_ref.url)
                .map_err(|error| format!("invalid proxy '{}': {}", proxy_ref.url, error))?;
            builder = builder.proxy(proxy);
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

    fn parse_connect_timeout(timeout: Option<&str>) -> Result<Option<Duration>, String> {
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

    fn parse_request_timeout(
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

    fn run_with_tokio_runtime<F>(future: F) -> Result<SecureHttpResponse, String>
        where F: Future<Output = Result<SecureHttpResponse, String>>
    {
        if tokio::runtime::Handle::try_current().is_ok() {
            log_http_error(
                "Tokio runtime already active",
                "Do not call GetWithTokioRuntime/PostWithTokioRuntime inside Tokio. Use Get(...).await or Post(...).await instead."
            );
            return Err("Tokio runtime already active".to_string());
        }

        let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
            Ok(runtime) => runtime,
            Err(error) => {
                log_http_error("Failed to create Tokio runtime", &error.to_string());
                return Err(error.to_string());
            }
        };

        runtime.block_on(future)
    }

    fn log_http_error(message: &'static str, detail: &str) {
        crate::Logging::Logger::Log::Dump(
            "{}: {}",
            crate::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Error,
            &[message, detail]
        );
    }
}
