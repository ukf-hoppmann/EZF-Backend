//! Authentication for privileged command-line operations.
//!
//! Operational CLI commands must prove knowledge of the effective Rocket
//! `secret_key`. The supplied value is never accepted as a command-line value,
//! because command-line arguments are commonly visible through process listings.

use crate::args::Args;
use rocket::{ config::SecretKey, Config };
use serde::{ de::value::{ Error as DeserializerError, StrDeserializer }, Deserialize };
use std::{ env, fmt, fs::File, io::{ self, IsTerminal, Read }, path::{ Path, PathBuf } };
use zeroize::Zeroizing;

pub(crate) const CLI_SECRET_ENV: &str = "EZFBACKEND_CLI_SECRET_KEY";
pub(crate) const CLI_SECRET_FILE_ENV: &str = "EZFBACKEND_CLI_SECRET_KEY_FILE";

const MAX_SECRET_INPUT_BYTES: u64 = 256;

#[derive(Debug)]
pub(crate) enum CliAuthError {
    RocketConfiguration,
    MissingConfiguredSecret,
    MissingCredential,
    NonUnicodeEnvironment(&'static str),
    InvalidCredentialFormat,
    Unauthorized,
    InteractiveStdin,
    SecretFileNotRegular(PathBuf),
    SecretInputTooLarge,
    ReadSecretFile {
        path: PathBuf,
        source: io::Error,
    },
    ReadStdin(io::Error),
}

impl fmt::Display for CliAuthError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RocketConfiguration =>
                formatter.write_str(
                    "Rocket configuration could not be loaded. Check ROCKET_CONFIG, ROCKET_PROFILE, and Rocket.toml."
                ),
            Self::MissingConfiguredSecret =>
                formatter.write_str(
                    "Rocket secret_key is not configured. Set ROCKET_SECRET_KEY or provide it through the active Rocket configuration."
                ),
            Self::MissingCredential =>
                write!(
                    formatter,
                    "no CLI credential supplied; use --secret-key-file, --secret-key-stdin, {CLI_SECRET_FILE_ENV}, or {CLI_SECRET_ENV}"
                ),
            Self::NonUnicodeEnvironment(name) => {
                write!(formatter, "environment variable {name} is not valid UTF-8")
            }
            Self::InvalidCredentialFormat =>
                formatter.write_str(
                    "the supplied CLI credential is not a valid Rocket secret_key (expected 44/88-character base64 or 64-character hexadecimal input)"
                ),
            Self::Unauthorized => formatter.write_str("the supplied CLI secret_key is invalid"),
            Self::InteractiveStdin =>
                formatter.write_str(
                    "refusing to read a secret from an echoing terminal; pipe it to --secret-key-stdin or use a protected secret file"
                ),
            Self::SecretFileNotRegular(path) => {
                write!(formatter, "CLI secret source '{}' is not a regular file", path.display())
            }
            Self::SecretInputTooLarge => {
                write!(formatter, "CLI secret input exceeds {MAX_SECRET_INPUT_BYTES} bytes")
            }
            Self::ReadSecretFile { path, source } => {
                write!(formatter, "failed to read CLI secret file '{}': {source}", path.display())
            }
            Self::ReadStdin(source) => {
                write!(formatter, "failed to read CLI secret from stdin: {source}")
            }
        }
    }
}

impl std::error::Error for CliAuthError {}

/// Verifies that a privileged CLI invocation knows the effective Rocket
/// `secret_key`.
///
/// The configured key is loaded through Rocket's normal Figment chain, so the
/// same precedence applies as during API startup: defaults, `Rocket.toml` (or
/// `ROCKET_CONFIG`), and finally `ROCKET_*` environment variables.
pub(crate) fn authorize(args: &Args) -> Result<(), CliAuthError> {
    let configured_key = configured_secret_key()?;
    let supplied_secret = supplied_secret(args)?;
    let supplied_key = parse_secret_key(normalize_secret(&supplied_secret)?)?;

    if supplied_key == configured_key {
        Ok(())
    } else {
        Err(CliAuthError::Unauthorized)
    }
}

fn configured_secret_key() -> Result<SecretKey, CliAuthError> {
    let config = Config::try_from(Config::figment()).map_err(
        |_| CliAuthError::RocketConfiguration
    )?;

    if !config.secret_key.is_provided() {
        return Err(CliAuthError::MissingConfiguredSecret);
    }

    Ok(config.secret_key)
}

fn supplied_secret(args: &Args) -> Result<Zeroizing<String>, CliAuthError> {
    if let Some(path) = args.secret_key_file.as_deref() {
        return read_secret_file(path);
    }

    if args.secret_key_stdin {
        return read_secret_stdin();
    }

    if let Some(path) = environment_path(CLI_SECRET_FILE_ENV)? {
        return read_secret_file(&path);
    }

    if let Some(secret) = environment_value(CLI_SECRET_ENV)? {
        return Ok(Zeroizing::new(secret));
    }

    Err(CliAuthError::MissingCredential)
}

fn environment_path(name: &'static str) -> Result<Option<PathBuf>, CliAuthError> {
    Ok(environment_value(name)?.map(PathBuf::from))
}

fn environment_value(name: &'static str) -> Result<Option<String>, CliAuthError> {
    let Some(value) = env::var_os(name) else {
        return Ok(None);
    };

    let value = value.into_string().map_err(|_| CliAuthError::NonUnicodeEnvironment(name))?;
    if value.is_empty() {
        Ok(None)
    } else {
        Ok(Some(value))
    }
}

fn read_secret_file(path: &Path) -> Result<Zeroizing<String>, CliAuthError> {
    let file = File::open(path).map_err(|source| CliAuthError::ReadSecretFile {
        path: path.to_path_buf(),
        source,
    })?;

    let metadata = file.metadata().map_err(|source| CliAuthError::ReadSecretFile {
        path: path.to_path_buf(),
        source,
    })?;

    if !metadata.is_file() {
        return Err(CliAuthError::SecretFileNotRegular(path.to_path_buf()));
    }

    read_limited(file).map_err(|source| CliAuthError::ReadSecretFile {
        path: path.to_path_buf(),
        source,
    })
}

fn read_secret_stdin() -> Result<Zeroizing<String>, CliAuthError> {
    let stdin = io::stdin();
    if stdin.is_terminal() {
        return Err(CliAuthError::InteractiveStdin);
    }

    read_limited(stdin.lock()).map_err(CliAuthError::ReadStdin)
}

fn read_limited(reader: impl Read) -> Result<Zeroizing<String>, io::Error> {
    let mut value = String::new();
    reader.take(MAX_SECRET_INPUT_BYTES + 1).read_to_string(&mut value)?;

    if (value.len() as u64) > MAX_SECRET_INPUT_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, CliAuthError::SecretInputTooLarge));
    }

    Ok(Zeroizing::new(value))
}

fn normalize_secret(value: &str) -> Result<&str, CliAuthError> {
    let value = value.trim_end_matches(|character| { character == '\r' || character == '\n' });

    if
        value.is_empty() ||
        (value.len() as u64) > MAX_SECRET_INPUT_BYTES ||
        value.trim() != value ||
        value.contains('\r') ||
        value.contains('\n')
    {
        return Err(CliAuthError::InvalidCredentialFormat);
    }

    Ok(value)
}

fn parse_secret_key(value: &str) -> Result<SecretKey, CliAuthError> {
    SecretKey::deserialize(StrDeserializer::<DeserializerError>::new(value)).map_err(
        |_| CliAuthError::InvalidCredentialFormat
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY_A: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
    const KEY_B: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e20";

    #[test]
    fn parses_and_compares_valid_rocket_secret_keys() {
        let first = parse_secret_key(KEY_A).expect("first key should parse");
        let same = parse_secret_key(KEY_A).expect("same key should parse");
        let different = parse_secret_key(KEY_B).expect("different key should parse");

        assert_eq!(first, same);
        assert_ne!(first, different);
    }

    #[test]
    fn permits_only_line_endings_around_secret_files() {
        assert_eq!(normalize_secret(&format!("{KEY_A}\n")).unwrap(), KEY_A);
        assert_eq!(normalize_secret(&format!("{KEY_A}\r\n")).unwrap(), KEY_A);
        assert!(normalize_secret(&format!(" {KEY_A}")).is_err());
        assert!(normalize_secret(&format!("{KEY_A} ")).is_err());
        assert!(normalize_secret(&format!("{KEY_A}\n{KEY_B}")).is_err());
    }

    #[test]
    fn rejects_invalid_secret_key_encodings() {
        assert!(parse_secret_key("not-a-secret-key").is_err());
        assert!(parse_secret_key(&"0".repeat(63)).is_err());
    }
}
