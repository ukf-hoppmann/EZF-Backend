/// Handles secure HTTP communications with support for various authentication methods and proxy configuration.
///
/// This module provides structures and functions for making secure HTTP requests using curl,
/// with support for SSL/TLS certificates, bearer token authentication, basic authentication,
/// and proxy servers.
///
/// # Structures
///
/// - `Proxy`: Configuration for proxy server settings
/// - `SecureHttpResponse`: Encapsulates the response from an HTTP request including status code,
///   headers, and response body
///
/// # Functions
///
/// - `Get()`: Performs a GET request with optional security, authentication, and proxy settings
/// - `Post()`: Performs a POST request with URL-encoded data and optional authentication
///
/// # Features
///
/// - SSL/TLS certificate support with passphrase protection
/// - Bearer token and basic authentication
/// - Proxy server support
/// - Self-signed certificate handling
/// - Automatic response parsing and HTTP status code extraction
/// - Fallback to native library implementation if curl is unavailable
///
/// # Example
///
/// ```ignore
/// let proxy = Proxy { url: "http://proxy.example.com:8080".to_string() };
/// let response = SecureHttpFactory::Get(
///     "/path/to/certs",
///     "https://api.example.com/endpoint",
///     true,
///     "token123",
///     JSON_HEADER,
///     "",
///     "passphrase",
///     false,
///     false,
///     Some(&proxy)
/// ).await;
/// ```
use crate::{ combine, Helper::CRLF };
use http::StatusCode;
use serde::Deserialize;
use substring::Substring;

pub const JSON_HEADER: &str = "Content-Type: application/json";
pub const FORM_HEADER: &str = "Content-Type: application/x-www-form-urlencoded";

#[derive(Default, Debug, Clone, Deserialize)]
pub struct Proxy {
    pub url: String,
}

#[derive(Debug, Clone)]
pub struct SecureHttpResponse {
    pub result: String,
    pub header: String,
    pub httpresultline: String,
    pub httpstatuscode: StatusCode,
    pub issuccessstatuscode: bool,
}

impl SecureHttpResponse {
    pub fn new() -> Self {
        Self {
            result: "".to_string(),
            header: "".to_string(),
            httpresultline: "".to_string(),
            httpstatuscode: StatusCode::NOT_FOUND,
            issuccessstatuscode: false,
        }
    }

    fn Parse(&mut self, response: &str) {
        //let s = response.clone();
        let bytes = response.as_bytes();

        self.result = String::from_utf8_lossy(bytes.as_ref()).to_string();

        let cResult = self.result.clone();

        let splitter = cResult.split(combine!(CRLF, CRLF));
        let zeilen: Vec<&str> = splitter.collect();
        let len = zeilen.len();

        if len >= 2 {
            let statusCode = self.GetStatusCode(zeilen[len - 2]);
            match statusCode {
                Ok(code) => {
                    let mut result = code == StatusCode::OK;
                    result = result || code == StatusCode::CREATED;
                    result = result || code == StatusCode::ACCEPTED;

                    self.issuccessstatuscode = result;
                    self.result = String::from_utf8_lossy(zeilen[len - 1].as_bytes()).to_string();
                }
                Err(error) => {
                    self.issuccessstatuscode = error;
                }
            }
        } else {
            self.issuccessstatuscode = false;
        }
    }

    fn GetStatusCode(&mut self, header: &str) -> Result<StatusCode, bool> {
        let zeilen: Vec<&str> = header.split(combine!(CRLF, CRLF)).collect();
        self.httpresultline = zeilen.first().unwrap().to_string();

        let n = 0;
        let v: Vec<&str> = header.split(' ').collect();
        let codevec: Vec<_> = v
            .into_iter()
            .enumerate()
            .filter_map(|(i, e)| if i > n { Some(e) } else { None })
            .collect();

        let mut rawCode: &str = codevec.first().unwrap();
        if !rawCode.is_empty() && rawCode.len() > 2 {
            self.header = header.to_string();

            rawCode = rawCode.substring(0, 3);
            if let Ok(code) = rawCode.parse::<u16>() {
                self.httpstatuscode = StatusCode::from_u16(code).unwrap();
            }

            return Ok(self.httpstatuscode);
        }

        Err(false)
    }
}

pub mod SecureHttpFactory {
    use super::{ Proxy, SecureHttpResponse };
    use crate::Helper::Functions::{ readfiletostring, to_static_str };
    use libloading::{ Library, Symbol };
    use std::env;
    use std::ffi::CString;
    use std::fs;
    use std::os::raw::c_char;
    use std::path::Path;
    use std::process::Command;
    use string_builder::Builder;
    use tiberius::Uuid;

    pub async fn Get(
        path: &str,
        endpoint: &str,
        issecured: bool /*= false */,
        token: &str /* empty */,
        header: &str /*= "Content-Type: application/json"*/,
        auth: &str /*null */,
        phrase: &'static str /*= null */,
        silent: bool,
        selfsignedcert: bool,
        proxy: Option<&Proxy>
    ) -> Option<SecureHttpResponse> {
        let mut builder = Builder::default();
        builder.append(format!("{}/{}.get", path, Uuid::new_v4().to_string()));
        let resultfile = builder.string().unwrap();

        builder = Builder::default();
        builder.append(endpoint);
        let url = builder.string().unwrap();

        let mut arguments: Vec<String> = vec![
            "-i".to_string(),
            "-X".to_string(),
            "GET".to_string(),
            url,
            "--output".to_string(),
            resultfile.clone()
        ];

        if let Some(proxyRef) = proxy {
            arguments.push("--proxy".to_string());
            arguments.push(proxyRef.url.clone());
        }

        if selfsignedcert {
            arguments.push("-k".to_string());
        }

        if silent {
            arguments.push("-sS".to_string());
        }

        if issecured && !phrase.is_empty() {
            builder = Builder::default();
            builder.append(format!("{}/key.pem", path));
            let keyfile = to_static_str(builder.string().unwrap());

            builder = Builder::default();
            builder.append(format!("{}/cert.pem", path));
            let certfile = to_static_str(builder.string().unwrap());

            builder = Builder::default();
            builder.append(format!("{}:{}", certfile, phrase));
            let cert = to_static_str(builder.string().unwrap());

            arguments.push("--key".to_string());
            arguments.push(keyfile.to_string());
            arguments.push("--cert".to_string());
            arguments.push(cert.to_string());
        }

        if !header.is_empty() || !token.is_empty() {
            arguments.push("-H".to_string());

            builder = Builder::default();
            if !header.is_empty() {
                builder.append(format!("{} ", header));
            }

            if !token.is_empty() {
                builder.append(format!("Authorization: Bearer {}", token));
            }

            arguments.push(builder.string().unwrap());
        }

        if !auth.is_empty() {
            arguments.push("--user".to_string());
            arguments.push(auth.to_string());
        }

        ProcessHttpResponse(&resultfile, &arguments)
    }

    pub async fn Post(
        path: &str,
        endpoint: &str,
        url_encoded_data: &[String],
        issecured: bool /*= true */,
        token: &str /*= null */,
        header: &str /*= "Content-Type: application/json"*/,
        timeout: &str /*= "5"*/,
        auth: &str /*= null*/,
        phrase: &'static str /*= null */,
        silent: bool,
        selfsignedcert: bool,
        proxy: Option<&Proxy>
    ) -> Option<SecureHttpResponse> {
        let mut builder = Builder::default();
        builder.append(format!("{}/{}.post", path, Uuid::new_v4().to_string()));
        let resultfile = builder.string().unwrap();

        builder = Builder::default();
        builder.append(endpoint);
        let url = builder.string().unwrap();

        let mut arguments: Vec<String> = vec![
            "-i".to_string(),
            "-X".to_string(),
            "POST".to_string(),
            url,
            "--output".to_string(),
            resultfile.clone(),
            "--connect-timeout".to_string(),
            timeout.to_string()
        ];

        if let Some(proxyRef) = proxy {
            arguments.push("--proxy".to_string());
            arguments.push(proxyRef.url.clone());
        }

        for item in url_encoded_data.iter() {
            arguments.push("--data-urlencode".to_string());
            arguments.push(item.to_string());
        }

        if selfsignedcert {
            arguments.push("-k".to_string());
        }

        if silent {
            arguments.push("-sS".to_string());
        }

        if !auth.is_empty() {
            arguments.push("-u".to_string());
            arguments.push(auth.to_string());
        }

        if issecured && !phrase.is_empty() {
            builder = Builder::default();
            builder.append(format!("{}/key.pem", path));
            let keyfile = to_static_str(builder.string().unwrap());

            builder = Builder::default();
            builder.append(format!("{}/cert.pem", path));
            let certfile = to_static_str(builder.string().unwrap());

            builder = Builder::default();
            builder.append(format!("{}:{}", certfile, phrase));
            let cert = to_static_str(builder.string().unwrap());

            arguments.push("--key".to_string());
            arguments.push(keyfile.to_string());
            arguments.push("--cert".to_string());
            arguments.push(cert.to_string());
        }

        if !header.is_empty() || !token.is_empty() {
            arguments.push("-H".to_string());

            builder = Builder::default();
            if !header.is_empty() {
                builder.append(format!("{} ", header));
            }

            if !token.is_empty() {
                builder.append(format!("Authorization: Bearer {}", token));
            }

            arguments.push(builder.string().unwrap());
        }

        ProcessHttpResponse(&resultfile, &arguments)
    }

    fn ProcessHttpResponse(
        resultfile: &str,
        arguments: &Vec<String>
    ) -> Option<SecureHttpResponse> {
        let mut response: Option<SecureHttpResponse> = None;
        let output = Command::new("curl")
            .args(arguments)
            .output()
            .unwrap_or_else(|e| panic!("failed to execute process: {}", e));

        let mut processed = Path::new(resultfile).exists() && output.status.success();

        if !processed {
            #[cfg(target_os = "linux")]
            let libname = "libRequester.so".to_string();
            #[cfg(target_os = "macos")]
            let libname = "libRequester.dylib".to_string();
            #[cfg(target_os = "windows")]
            let libname = "Requester.dll".to_string();

            let libpath = format!(
                "{}/{}",
                to_static_str(env::current_dir().unwrap().display().to_string()),
                libname
            );

            unsafe {
                type CurlFunction = fn(i32, *const *const c_char) -> i32;
                let lib_result = Library::new(libpath);
                if let Ok(lib) = lib_result.as_ref() {
                    let functionResult = lib.get::<Symbol<CurlFunction>>("Operate".as_bytes());
                    if functionResult.is_ok() {
                        let mut new_args = arguments.clone();
                        new_args.insert(0, "curl".to_string());
                        let cstr_argv: Vec<_> = new_args
                            .iter_mut()
                            .map(|arg| CString::new(arg.as_str()).unwrap())
                            .collect();

                        let mut p_argv: Vec<_> = cstr_argv
                            .iter()
                            .map(|arg| arg.as_ptr())
                            .collect();

                        p_argv.push(std::ptr::null());
                        let p: *const *const c_char = p_argv.as_ptr();
                        let len: i32 = new_args.len().try_into().unwrap();

                        let operation = functionResult.unwrap();
                        processed = 0 == operation(len, p);
                        processed = processed && Path::new(resultfile).exists();
                    }
                }
            }
        }

        if processed {
            let readResult = readfiletostring(resultfile);
            if readResult.is_ok() {
                let data = readResult.unwrap();
                if !data.is_empty() {
                    let mut result = SecureHttpResponse::new();
                    result.Parse(&data);
                    response = Some(result);
                }
            }

            let _ = fs::remove_file(resultfile);
        }

        response
    }
}
