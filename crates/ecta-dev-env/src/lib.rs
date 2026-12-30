//! The read-only key source of development runs: the process environment and the repository's
//! `.env` (`adr-012`). Only a build with the feature `dev-env` holds this code.

#[cfg(not(debug_assertions))]
compile_error!(
    "ecta-dev-env reads keys from .env and the environment: it cannot be part of a release build. Build without the dev-env feature."
);

use std::ffi::OsString;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use ecta_core::{ApiKey, KeyError, KeyName, KeyStore};

/// The variable that holds a key, in the environment and in `.env`.
fn variable(name: KeyName) -> &'static str {
    match name {
        KeyName::Llm => "LLM_API_KEY",
    }
}

/// The `.env` of the repository the program was built from.
fn repository_env_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.env")
}

/// The key a `.env` file gives under the name.
///
/// No error of the reader is passed on: its text repeats the line, which may hold a key. A line
/// that cannot be read is an error only when the name is found nowhere else.
fn from_file(path: &Path, name: &str) -> Result<Option<ApiKey>, KeyError> {
    const UNREADABLE: KeyError = KeyError::Invalid("the .env file cannot be read");
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(UNREADABLE),
    };
    // Some Windows editors start a file with a byte order mark, which the reader of lines refuses.
    let lines = dotenvy::from_read_iter(text.strip_prefix('\u{feff}').unwrap_or(&text).as_bytes());
    let mut bad_line = false;
    for line in lines {
        match line {
            Ok((found, value)) if found == name && value.is_empty() => return Ok(None),
            Ok((found, value)) if found == name => return ApiKey::new(value).map(Some),
            Ok(_) => {}
            Err(_) => bad_line = true,
        }
    }
    if bad_line { Err(UNREADABLE) } else { Ok(None) }
}

/// The keys found when the program started. It cannot be written.
#[derive(Debug)]
pub struct EnvKeyStore {
    llm: Result<Option<ApiKey>, KeyError>,
}

impl EnvKeyStore {
    /// Reads the environment and the repository's `.env`.
    pub fn load() -> Self {
        Self::load_from(&repository_env_file(), |name| std::env::var_os(name))
    }

    /// Reads a key from `variable`, the process environment, and if it has none there from the
    /// file. A file that does not exist holds nothing. A key that cannot be read is an error
    /// when it is asked for.
    pub fn load_from(env_file: &Path, environment: impl Fn(&str) -> Option<OsString>) -> Self {
        let name = variable(KeyName::Llm);
        let llm = match environment(name).filter(|value| !value.is_empty()) {
            Some(value) => value
                .into_string()
                .map_err(|_| KeyError::Invalid("it is not text"))
                .and_then(|value| ApiKey::new(value).map(Some)),
            None => from_file(env_file, name),
        };
        Self { llm }
    }
}

impl KeyStore for EnvKeyStore {
    async fn get(&self, name: KeyName) -> Result<Option<ApiKey>, KeyError> {
        match name {
            KeyName::Llm => self.llm.clone(),
        }
    }

    async fn set(&self, _: KeyName, _: &ApiKey) -> Result<(), KeyError> {
        Err(KeyError::ReadOnly)
    }

    async fn remove(&self, _: KeyName) -> Result<bool, KeyError> {
        Err(KeyError::ReadOnly)
    }
}
