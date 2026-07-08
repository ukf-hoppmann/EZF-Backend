//! # Helper Module
//!
//! This module provides various helper utilities and macros for the EZF-Backend project.
//!
//! ## Modules
//! - `Environment`: Environment-related helpers.
//! - `EventHandling`: Event handling utilities.
//!
//! ## Macros
//! - `do_loop!`: A macro for creating a do-while loop.
//! - `combine!`: A macro for concatenating two string literals at compile time.
//!
//! ## Constants
//! - `LF`: Linefeed character (`\n`).
//! - `CR`: Carriage return character (`\r`).
//! - `CRLF`: Carriage return + linefeed (`\r\n`).
//! - `HOMEPATH`: Name of the environment variable for the backend home directory.
//!
//! ## Submodules
//! - `vectorize`: Serialization and deserialization helpers for collections.
//! - `Functions`: General-purpose helper functions, including file I/O, string manipulation, and logger registration.
//!
//! ## Notable Functions (in `Functions`)
//! - `stripslashes`: Removes backslashes from a string, similar to PHP's `stripslashes`.
//! - `is_empty_json_value`: Checks if a `serde_json::Value` is null or an empty string.
//! - `to_static_str`: Converts a `String` to a static string slice.
//! - `getHomeDir`: Retrieves the backend home directory from the environment.
//! - `getPluginRootDir`: Gets the plugin root directory based on the home directory and build mode.
//! - `readfiletobytes`: Reads a file into a byte vector.
//! - `readfiletostring`: Reads a file into a string.
//! - `writefilefrombytes`: Writes a byte vector to a file.
//! - `writefilefromstring`: Writes a string to a file.
//! - `readinifile`: Reads an INI-like file into a `HashMap`.
//! - `getsubsituteplaceholder`: Substitutes placeholders in a configuration string using values from an INI file.
//! - `RegisterLogger`: Registers a logger with the specified configuration.
//!
//! ## Usage
//! Import the required functions, macros, or constants from this module as needed in your project.
pub mod Environment;
pub mod EventHandling;

#[macro_export]
macro_rules! do_loop {
    ($body:block while $cond:expr) => (
        {
    let mut first = true;
    while ::core::mem::replace(&mut first, false) || $cond
        $body
        }
    );
}

#[macro_export]
macro_rules! combine {
    ($A:expr, $B:expr) => {
        {
        const A: &str = $A;
        const B: &str = $B;
        const LEN: usize = A.len() + B.len();
        const fn combined() -> [u8; LEN] {
            let mut out = [0u8; LEN];
            out = copy_slice(A.as_bytes(), out, 0);
            out = copy_slice(B.as_bytes(), out, A.len());
            out
        }
        const fn copy_slice(input: &[u8], mut output: [u8; LEN], offset: usize) -> [u8; LEN] {
            let mut index = 0;
            loop {
                output[offset + index] = input[index];
                index += 1;
                if index == input.len() {
                    break;
                }
            }
            output
        }
        const RESULT: &[u8] = &combined();
        // how bad is the assumption that `&str` and `&[u8]` have the same layout?
        const RESULT_STR: &str = unsafe { std::mem::transmute(RESULT) };
        RESULT_STR
        }
    };
}

/// <summary>
/// the linefeed constant.
/// </summary>
pub const LF: &'static str = "\n";
/// <summary>
/// the carriage return constant.
/// </summary>
pub const CR: &'static str = "\r";
/// <summary>
/// the carriage return linefeed constant.
/// </summary>
pub const CRLF: &'static str = combine!(CR, LF);
/// <summary>
/// home path variable
/// </summary>
const HOMEPATH: &'static str = "EZFBACKEND_HOME";

pub mod vectorize {
    use serde::{ Deserialize, Deserializer, Serialize, Serializer };
    use std::iter::FromIterator;

    pub fn serialize<'a, T, K, V, S>(target: T, ser: S) -> Result<S::Ok, S::Error>
        where
            S: Serializer,
            T: IntoIterator<Item = (&'a K, &'a V)>,
            K: Serialize + 'a,
            V: Serialize + 'a
    {
        let container: Vec<_> = target.into_iter().collect();
        serde::Serialize::serialize(&container, ser)
    }

    pub fn deserialize<'de, T, K, V, D>(des: D) -> Result<T, D::Error>
        where
            D: Deserializer<'de>,
            T: FromIterator<(K, V)>,
            K: Deserialize<'de>,
            V: Deserialize<'de>
    {
        let container: Vec<_> = serde::Deserialize::deserialize(des)?;
        Ok(T::from_iter(container.into_iter()))
    }
}

/*
 * This module is used to provide helper functions
 */
pub mod Functions {
    use crate::Logging::{ self, Logger::Log };
    use anyhow::Result;
    use base64::{ DecodeError, Engine, engine::general_purpose };
    use std::{
        collections::HashMap,
        env,
        fs::File,
        io::{ self, Read, Write },
        ops::Deref,
        path::{ Path, PathBuf },
        sync::Mutex,
    };
    use strfmt::strfmt;

    pub fn create_recursive_pattern(combi: (bool, bool)) -> String {
        let (full, step) = combi;
        format!("{},{}", full.to_string(), step.to_string())
    }

    // This function is used to remove backslashes from a string, similar to PHP's `stripslashes`.
    pub fn stripslashes(s: &str) -> Option<String> {
        let mut n = String::new();

        let mut chars = s.chars();

        while let Some(c) = chars.next() {
            n.push(match c {
                '\\' => chars.next()?,
                c => c,
            });
        }

        Some(n)
    }

    /*
     * This function is used to check if a serde_json::Value is null or an empty string.
     */
    pub fn is_empty_json_value(v: &serde_json::Value) -> bool {
        v.is_null() ||
            v
                .as_str()
                .map(|s| s.trim().is_empty())
                .unwrap_or(false)
    }

    /*
     * This function is used to convert a string to a static string
     */
    pub fn to_static_str(s: String) -> &'static str {
        Box::leak(s.into_boxed_str())
    }

    /*
     * This function is used to get the backend home directory
     */
    pub fn getHomeDir() -> &'static str {
        let envresult = env::var(super::HOMEPATH);
        let path = PathBuf::from(envresult.unwrap());
        to_static_str(path.to_str().unwrap().to_string())
    }

    /*
     * This function is used to get the backend plugin root directory
     */
    pub fn getPluginRootDir() -> &'static str {
        let mut path = PathBuf::from(getHomeDir());
        path.push("deployment");
        #[cfg(debug_assertions)]
        path.push("debug");
        #[cfg(not(debug_assertions))]
        path.push("release");
        path.push("plugins");
        to_static_str(path.to_str().unwrap().to_string())
    }

    /*
     * This function is used to read a file to bytes
     */
    pub fn readfiletobytes(path: impl AsRef<Path>) -> Result<Vec<u8>> {
        let ref f = File::open(path)?;
        let mutFile = Mutex::new(f);
        let mut file = mutFile.lock().unwrap();

        let mut buf = Vec::new();
        file.read_to_end(&mut buf)?;
        Ok(buf)
    }

    /*
     * This function is used to read a file to string
     */
    pub fn readfiletostring(path: impl AsRef<Path>) -> Result<String> {
        let ref f = File::open(path)?;
        let mutFile = Mutex::new(f);
        let mut file = mutFile.lock().unwrap();

        let mut strData = String::new();
        file.read_to_string(&mut strData)?;
        Ok(strData)
    }

    /*
     * This function is used to write a file from bytes
     */
    pub fn writefilefrombytes(path: impl AsRef<Path>, data: &Vec<u8>) -> io::Result<usize> {
        let ref f = File::create(path)?;
        let mutFile = Mutex::new(f);
        let mut file = mutFile.lock().unwrap();

        let result = file.write(&mut data.to_vec())?;
        Ok(result)
    }

    /*
     * This function is used to write a file from string
     */
    pub fn writefilefromstring(path: impl AsRef<Path>, data: &String) -> io::Result<usize> {
        writefilefrombytes(path, data.deref().as_bytes().to_vec().as_ref())
    }

    pub fn readinifile(inifile: PathBuf) -> anyhow::Result<HashMap<String, String>, ()> {
        let mut hashmap = HashMap::new();

        let contentResult = readfiletostring(inifile);
        if let Ok(content) = contentResult.as_ref() {
            #[cfg(target_os = "linux")]
            let lines: Vec<&str> = content.split(super::LF).collect::<Vec<&str>>();
            #[cfg(target_os = "macos")]
            let lines: Vec<&str> = content.split(super::LF).collect::<Vec<&str>>();
            #[cfg(target_os = "windows")]
            let lines: Vec<&str> = content.split(super::CRLF).collect::<Vec<&str>>();

            for line in lines.iter() {
                #[cfg(target_os = "linux")]
                let lineTupleOption = line.trim_end_matches(super::LF).split_once('|');
                #[cfg(target_os = "macos")]
                let lineTupleOption = line.trim_end_matches(super::LF).split_once('|');
                #[cfg(target_os = "windows")]
                let lineTupleOption = line.trim_end_matches(super::CRLF).split_once('|');

                if let Some(lineTuple) = lineTupleOption {
                    hashmap.insert(lineTuple.0.to_string(), lineTuple.1.to_string());
                }
            }

            return Ok(hashmap.clone());
        }

        Err(())
    }

    pub fn getsubsituteplaceholder(
        inifile: PathBuf,
        placeholdertoken: &'static str,
        configStr: &str
    ) -> anyhow::Result<String, ()> {
        let contentResult = readinifile(PathBuf::from(inifile));
        let result = contentResult.is_ok();
        if result {
            let contentMap = contentResult.as_ref().unwrap();
            if let Some(placeholdertemplate) = contentMap.get(placeholdertoken) {
                let mut vars = HashMap::new();
                vars.insert(placeholdertoken.to_string(), placeholdertemplate.as_str());
                let substitutedPlaceholder = strfmt(&configStr, &vars).unwrap_or_default();

                return Ok(substitutedPlaceholder);
            }
        }

        Err(())
    }

    /*
     * This function is used to register the logger
     */
    pub fn RegisterLogger(
        logfilename: &str,
        logconfig: &str,
        outputpath: &str,
        level: &str
    ) -> bool {
        let config = format!("{}={}", Logging::LogConstants::PARAM_SERVER_LOGCONFIG, logconfig);
        let output = format!(
            "{}={}",
            Logging::LogConstants::PARAM_SERVER_LOGOUTPUTPATH,
            outputpath
        );
        let filename = format!(
            "{}={}",
            Logging::LogConstants::PARAM_SERVER_LOGFILENAME,
            logfilename
        );
        let level = format!("{}={}", Logging::LogConstants::PARAM_LOGLEVEL, level);

        let args: Vec<String> = vec![config, output, filename, level];
        Log::RegisterLogger(&args)
    }

    pub fn DecodeBase64(encoded: &str) -> Result<Vec<u8>, DecodeError> {
        let decoded = [
            &general_purpose::URL_SAFE_NO_PAD,
            &general_purpose::STANDARD_NO_PAD,
            &general_purpose::URL_SAFE,
            &general_purpose::STANDARD,
        ]
            .into_iter()
            .find_map(|engine| engine.decode(&encoded).ok())
            .ok_or_else(|| DecodeError::InvalidPadding);

        decoded
    }
}
