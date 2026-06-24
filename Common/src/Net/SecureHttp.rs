//! This module provides secure HTTP request and response handling utilities, including support for proxies, self-signed certificates, and custom authentication.
//!
//! # Overview
//!
//! - Defines the `SecureHttpResponse` struct for encapsulating HTTP response data, including status code, headers, and result body.
//! - Provides the `Proxy` struct for specifying proxy settings.
//! - Contains the `SecureHttpFactory` module with asynchronous `Get` and `Post` functions for performing HTTP requests using `curl` as a subprocess, with extensive options for security and customization.
//! - Handles response parsing, status code extraction, and optional fallback to a dynamic library for HTTP operations if the subprocess fails.
//!
//! # Features
//!
//! - Supports both secured (mutual TLS) and unsecured HTTP(S) requests.
//! - Allows custom headers, tokens, and basic authentication.
//! - Handles proxies and self-signed certificates.
//! - Parses HTTP responses to extract status codes and result bodies.
//! - Cleans up temporary files after processing responses.
//!
//! # Usage
//!
//! Use the `SecureHttpFactory::Get` and `SecureHttpFactory::Post` async functions to perform HTTP requests. The response is parsed into a `SecureHttpResponse` struct, which provides access to the result, headers, status code, and success status.
//!
//! # Example
//!
//! ```rust
//! use crate::Net::SecureHttp::{SecureHttpFactory, Proxy};
//!
//! let response = SecureHttpFactory::Get(
//!     "/tmp",
//!     "https://example.com/api",
//!     false,
//!     "",
//!     "Content-Type: application/json",
//!     "",
//!     "",
//!     false,
//!     false,
//!     None
//! ).await;
//! if let Some(resp) = response {
//!     println!("Status: {:?}", resp.httpstatuscode);
//!     println!("Body: {}", resp.result);
//! }
//! ```
//!
//! # Notes
//!
//! - Requires `curl` to be available in the system path.
//! - Uses temporary files to store HTTP responses before parsing.
//! - Optionally loads a dynamic library (`libRequester`) for HTTP operations if the subprocess fails.
//! - Designed for use in environments where direct HTTP client libraries may not be available or suitable.
#![allow(unused_must_use)]
#![allow(unused_variables)]

/// Imports the `combine` item from the current crate and the `CRLF` constant from the `Helper` module.
///
/// - `combine`: Likely a function or macro used for combining or processing data.
/// - `Helper::CRLF`: A constant representing the carriage return and line feed sequence, commonly used in HTTP protocols.
use crate::{ combine, Helper::CRLF };
use http::StatusCode;
use serde::Deserialize;
use substring::Substring;

pub const JSONHEADER: &'static str = "Content-Type: application/json";

#[derive(Default, Debug, Clone, Deserialize)]
pub struct Proxy {
    pub url: String,
}

/// <summary>
/// Secure json response.
/// </summary>
#[derive(Debug, Clone)]
pub struct SecureHttpResponse {
    /// <summary>
    /// Gets the result.
    /// </summary>
    /// <value>The result.</value>
    pub result: String,
    /// <summary>
    /// Gets the header.
    /// </summary>
    /// <value>The header.</value>
    pub header: String,
    /// <summary>
    /// Gets the http result line.
    /// </summary>
    /// <value>The http result line.</value>
    pub httpresultline: String,
    /// <summary>
    /// Gets the status code.
    /// </summary>
    /// <value>The status code.</value>
    pub httpstatuscode: StatusCode,
    /// <summary>
    /// Gets a value indicating whether this
    /// <see cref="T:ZPM.Base.Implementation.Communication.Web.SecureJsonResponse"/> is success status code.
    /// </summary>
    /// <value><c>true</c> if is success status code; otherwise, <c>false</c>.</value>
    pub issuccessstatuscode: bool,
}

impl SecureHttpResponse {
    /// <summary>
    /// Initializes a new instance of the
    /// <see cref="T:ZPM.Base.Implementation.Communication.Web.SecureHttpResponse"/> class.
    /// </summary>
    pub fn new() -> Self {
        Self {
            result: "".to_string(),
            header: "".to_string(),
            httpresultline: "".to_string(),
            httpstatuscode: StatusCode::NOT_FOUND,
            issuccessstatuscode: false,
        }
    }

    /// <summary>
    /// Status the specified code.
    /// </summary>
    /// <param name="response">Code.</param>
    fn Parse(&mut self, response: &String) {
        let s = response.clone();
        let bytes = s.into_bytes();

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

    /// <summary>
    /// Gets the status code.
    /// </summary>
    /// <returns>The status code.</returns>
    /// <param name="header">Header.</param>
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

/// <summary>
/// Secure http helper.
/// </summary>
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

    /// <summary>
    /// Get the specified scriptPath, baseAdr, endpoint, isSecured, token and auth.
    /// </summary>
    /// <returns>The get.</returns>
    /// <param name="path">Script path.</param>
    /// <param name="baseAdr">Base adr.</param>
    /// <param name="endpoint">Endpoint.</param>
    /// <param name="isSecured">If set to <c>true</c> is secured.</param>
    /// <param name="token">Token.</param>
    /// <param name="auth">Auth.</param>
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
            // } else {
            //     arguments.push("--noproxy".to_string());
            //     #[cfg(target_os = "windows")]
            //     arguments.push("\"\"".to_string());
            //     #[cfg(target_os = "linux")]
            //     arguments.push("'*'".to_string());
            //     #[cfg(target_os = "macos")]
            //     arguments.push("'*'".to_string());
        }

        if selfsignedcert {
            arguments.push("-k".to_string());
        }

        if silent {
            arguments.push("-s".to_string());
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

    /// <summary>
    /// Post the specified scriptPath, baseAdr, endpoint, contentValue, isSecured, token, header, timeout and auth.
    /// </summary>
    /// <returns>The post.</returns>
    /// <param name="path">Script path.</param>
    /// <param name="baseAdr">Base adr.</param>
    /// <param name="endpoint">Endpoint.</param>
    /// <param name="contentValue">Content value.</param>
    /// <param name="isSecured">If set to <c>true</c> is secured.</param>
    /// <param name="token">Token.</param>
    /// <param name="header">Header.</param>
    /// <param name="timeout">Timeout.</param>
    /// <param name="auth">Auth.</param>
    pub async fn Post(
        path: &str,
        endpoint: &str,
        contentvalue: &str,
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

        builder = Builder::default();
        builder.append(format!("@{}", contentvalue));
        let content = builder.string().unwrap();

        let mut arguments: Vec<String> = vec![
            "-i".to_string(),
            "-X".to_string(),
            "POST".to_string(),
            url,
            "--data".to_string(),
            content,
            "--output".to_string(),
            resultfile.clone(),
            "--connect-timeout".to_string(),
            timeout.to_string()
        ];

        if let Some(proxyRef) = proxy {
            arguments.push("--proxy".to_string());
            arguments.push(proxyRef.url.clone());
            // } else {
            //     arguments.push("--noproxy".to_string());
            //     #[cfg(target_os = "windows")]
            //     arguments.push("\"\"".to_string());
            //     #[cfg(target_os = "linux")]
            //     arguments.push("'*'".to_string());
            //     #[cfg(target_os = "macos")]
            //     arguments.push("'*'".to_string());
        }

        if selfsignedcert {
            arguments.push("-k".to_string());
        }

        if silent {
            arguments.push("-s".to_string());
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

    /// <summary>
    /// Proccess the http response and parse the content
    /// </summary>
    /// <returns>ProcessHttpResponse</returns>
    /// <param name="resultfile">Script path.</param>
    /// <param name="arguments">Base adr.</param>
    fn ProcessHttpResponse(
        resultfile: &String,
        arguments: &Vec<String>
    ) -> Option<SecureHttpResponse> {
        let mut response: Option<SecureHttpResponse> = None;
        let output = Command::new("curl")
            .args(arguments)
            .output()
            .unwrap_or_else(|e| panic!("failed to execute process: {}", e));

        let mut processed = Path::new(resultfile).exists();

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

            fs::remove_file(resultfile);
        }

        response
    }
}
