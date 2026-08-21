//! # Helper Module
//!
//! General-purpose helper utilities used by the backend.

pub mod Environment;
pub mod EventHandling;

#[macro_export]
macro_rules! do_loop {
    ($body:block while $cond:expr) => {
        {
        let mut first = true;
        while ::core::mem::replace(&mut first, false) || $cond $body
        }
    };
}

/// Compile-time string concatenation for string literals.
#[macro_export]
macro_rules! combine {
    ($a:literal, $b:literal) => {
        concat!($a, $b)
    };
}

/// Linefeed character.
pub const LF: &str = "\n";
/// Carriage return character.
pub const CR: &str = "\r";
/// Carriage return + linefeed.
pub const CRLF: &str = "\r\n";

/// Name of the environment variable for the backend home directory.
const HOMEPATH: &str = "EZFBACKEND_HOME";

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
        Ok(T::from_iter(container))
    }
}

#[allow(non_snake_case)]
pub mod Functions {
    use crate::Logging::{ self, Logger::Log };
    use anyhow::Result;
    use base64::{ engine::general_purpose, DecodeError, Engine };
    use std::{ collections::HashMap, env, fs, io, path::{ Path, PathBuf }, sync::OnceLock };
    use strfmt::strfmt;
    use serde_json::{ Error, Value };

    static HOME_DIR: OnceLock<String> = OnceLock::new();

    pub fn format_json_without_escape_sequences(raw: &str) -> Result<String, Error> {
        let trimmed = raw.trim();

        let normalized = if
            trimmed.len() >= 4 &&
            trimmed.starts_with("\"\"") &&
            trimmed.ends_with("\"\"")
        {
            &trimmed[1..trimmed.len() - 1]
        } else {
            trimmed
        };

        let mut value: Value = serde_json::from_str(normalized)?;

        loop {
            match value {
                Value::String(inner_json) => {
                    value = serde_json::from_str(&inner_json)?;
                }

                actual_json => {
                    return serde_json::to_string_pretty(&actual_json);
                }
            }
        }
    }

    pub fn create_recursive_pattern(combi: (bool, bool)) -> String {
        let (full, step) = combi;
        format!("{full},{step}")
    }

    pub fn stripslashes(s: &str) -> Option<String> {
        let mut output = String::with_capacity(s.len());
        let mut chars = s.chars();

        while let Some(ch) = chars.next() {
            match ch {
                '\\' => output.push(chars.next()?),
                other => output.push(other),
            }
        }

        Some(output)
    }

    pub fn is_empty_json_value(v: &serde_json::Value) -> bool {
        v.is_null() ||
            v
                .as_str()
                .map(|s| s.trim().is_empty())
                .unwrap_or(false)
    }

    pub fn getHomeDir<'r>() -> &'r str {
        HOME_DIR.get_or_init(|| {
            let path = env::var(super::HOMEPATH).unwrap_or_default();
            PathBuf::from(path).to_string_lossy().into_owned()
        }).as_str()
    }

    pub fn getPluginRootDir() -> String {
        let mut path = PathBuf::from(getHomeDir());
        path.push("deployment");
        #[cfg(debug_assertions)]
        path.push("debug");
        #[cfg(not(debug_assertions))]
        path.push("release");
        path.push("plugins");
        path.to_string_lossy().into_owned()
    }

    pub fn readfiletobytes(path: impl AsRef<Path>) -> Result<Vec<u8>> {
        Ok(fs::read(path)?)
    }

    pub fn readfiletostring(path: impl AsRef<Path>) -> Result<String> {
        Ok(fs::read_to_string(path)?)
    }

    pub fn writefilefrombytes(path: impl AsRef<Path>, data: &[u8]) -> io::Result<usize> {
        fs::write(path, data)?;
        Ok(data.len())
    }

    pub fn writefilefromstring(path: impl AsRef<Path>, data: &str) -> io::Result<usize> {
        writefilefrombytes(path, data.as_bytes())
    }

    pub fn readinifile(inifile: PathBuf) -> anyhow::Result<HashMap<String, String>, ()> {
        let content = readfiletostring(inifile).map_err(|_| ())?;
        let mut hashmap = HashMap::new();

        for line in content.lines() {
            let line = line.trim_end_matches('\r');
            if let Some((key, value)) = line.split_once('|') {
                hashmap.insert(key.to_string(), value.to_string());
            }
        }

        Ok(hashmap)
    }

    pub fn getsubsituteplaceholder(
        inifile: PathBuf,
        placeholdertoken: &'static str,
        configStr: &str
    ) -> anyhow::Result<String, ()> {
        let content_map = readinifile(inifile)?;
        let placeholdertemplate = content_map.get(placeholdertoken).ok_or(())?;

        let mut vars = HashMap::new();
        vars.insert(placeholdertoken.to_string(), placeholdertemplate.as_str());

        strfmt(configStr, &vars).map_err(|_| ())
    }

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
        [
            &general_purpose::URL_SAFE_NO_PAD,
            &general_purpose::STANDARD_NO_PAD,
            &general_purpose::URL_SAFE,
            &general_purpose::STANDARD,
        ]
            .into_iter()
            .find_map(|engine| engine.decode(encoded).ok())
            .ok_or(DecodeError::InvalidPadding)
    }
}
