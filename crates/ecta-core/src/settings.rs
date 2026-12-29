//! Typed application settings, validated when loaded.
//!
//! An error names the setting and never repeats its value, so a key pasted into the wrong place
//! cannot reach a message or a log.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::Path;

use serde_json::Value;

const LLM_URL: &str = "LLM_URL";
const LLM_MODEL: &str = "LLM_MODEL";
const LLM_THINKING: &str = "LLM_THINKING";

const DEFAULT_LLM_URL: &str = "https://api.deepseek.com";
const DEFAULT_LLM_MODEL: &str = "deepseek-flash";

/// Why settings were refused.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("setting {field} {reason}")]
    Invalid { field: String, reason: &'static str },
    #[error("the settings file is not valid JSON (line {line}, column {column})")]
    Syntax { line: usize, column: usize },
    #[error("the settings file must hold one JSON object")]
    NotAnObject,
    #[error("cannot read the settings file: {0}")]
    Unreadable(io::ErrorKind),
}

fn invalid(field: &str, reason: &'static str) -> SettingsError {
    SettingsError::Invalid {
        field: field.to_owned(),
        reason,
    }
}

/// The settings of the app and the ingestion tool. They never hold a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    llm_url: String,
    llm_model: String,
    llm_thinking: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            llm_url: DEFAULT_LLM_URL.to_owned(),
            llm_model: DEFAULT_LLM_MODEL.to_owned(),
            llm_thinking: false,
        }
    }
}

impl Settings {
    /// Reads the settings from named values. Other names are ignored, and an empty value means
    /// the default.
    pub fn from_map(values: &BTreeMap<String, String>) -> Result<Self, SettingsError> {
        let value = |name: &str| values.get(name).map(String::as_str);
        let thinking = match value(LLM_THINKING).map(str::trim) {
            None | Some("") => None,
            Some("true") => Some(true),
            Some("false") => Some(false),
            Some(_) => return Err(invalid(LLM_THINKING, "must be true or false")),
        };
        Self::validated(value(LLM_URL), value(LLM_MODEL), thinking)
    }

    /// Reads `settings.json`. A file that does not exist gives the defaults; a setting the file
    /// should not hold, such as a key, is refused.
    pub fn load(path: &Path) -> Result<Self, SettingsError> {
        let content = match fs::read_to_string(path) {
            Ok(content) => content,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(SettingsError::Unreadable(error.kind())),
        };
        // Some Windows editors start a UTF-8 file with a byte order mark.
        let json = content.strip_prefix('\u{feff}').unwrap_or(&content);
        // Only the position of a parse error is kept: its text could repeat a value.
        let parsed: Value = serde_json::from_str(json).map_err(|error| SettingsError::Syntax {
            line: error.line(),
            column: error.column(),
        })?;
        let Value::Object(fields) = parsed else {
            return Err(SettingsError::NotAnObject);
        };

        let (mut url, mut model, mut thinking) = (None, None, None);
        for (name, value) in &fields {
            match name.as_str() {
                LLM_URL => url = Some(text(LLM_URL, value)?),
                LLM_MODEL => model = Some(text(LLM_MODEL, value)?),
                LLM_THINKING => {
                    let flag = value.as_bool();
                    thinking =
                        Some(flag.ok_or_else(|| invalid(LLM_THINKING, "must be true or false"))?);
                }
                _ => return Err(invalid(name, "is not a known setting")),
            }
        }
        Self::validated(url, model, thinking)
    }

    /// The address of the LLM service.
    pub fn llm_url(&self) -> &str {
        &self.llm_url
    }

    pub fn llm_model(&self) -> &str {
        &self.llm_model
    }

    /// Whether the model is asked to think before it answers.
    pub fn llm_thinking(&self) -> bool {
        self.llm_thinking
    }

    fn validated(
        url: Option<&str>,
        model: Option<&str>,
        thinking: Option<bool>,
    ) -> Result<Self, SettingsError> {
        let given = |value: Option<&str>| {
            value
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
        };
        let defaults = Self::default();
        let llm_url = given(url).unwrap_or(defaults.llm_url);
        check_url(&llm_url).map_err(|reason| invalid(LLM_URL, reason))?;
        let llm_model = given(model).unwrap_or(defaults.llm_model);
        if llm_model
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(invalid(
                LLM_MODEL,
                "must not hold spaces or control characters",
            ));
        }
        Ok(Self {
            llm_url,
            llm_model,
            llm_thinking: thinking.unwrap_or(defaults.llm_thinking),
        })
    }
}

fn text<'a>(field: &str, value: &'a Value) -> Result<&'a str, SettingsError> {
    value.as_str().ok_or_else(|| invalid(field, "must be text"))
}

/// Accepts `https` addresses, and `http` only to this computer.
///
/// It is deliberately stricter than the URL standard: every character that an HTTP library could
/// read in another way (`\`, `@`, `%` or non-ASCII in the host) is refused, so the address that
/// was checked is the one that is called.
fn check_url(url: &str) -> Result<(), &'static str> {
    const MALFORMED: &str = "is not a valid web address";
    if !url.chars().all(|c| c.is_ascii_graphic() && c != '\\') {
        return Err(MALFORMED);
    }
    if url.contains(['?', '#']) {
        return Err("must not hold a query or a fragment");
    }
    let (scheme, rest) = url.split_once("://").ok_or(MALFORMED)?;
    if scheme != "https" && scheme != "http" {
        return Err("must start with https://");
    }
    let authority = rest.split('/').next().unwrap_or_default();
    if authority.contains('@') {
        return Err("must not hold a user name or password");
    }
    let (loopback, port) = if let Some(bracketed) = authority.strip_prefix('[') {
        let (host, after) = bracketed.split_once(']').ok_or(MALFORMED)?;
        let address: Ipv6Addr = host.parse().map_err(|_| MALFORMED)?;
        let port = match after {
            "" => None,
            _ => Some(after.strip_prefix(':').ok_or(MALFORMED)?),
        };
        (address.is_loopback(), port)
    } else {
        let (host, port) = match authority.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (authority, None),
        };
        let named = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '.';
        if host.is_empty() || !host.chars().all(named) {
            return Err(MALFORMED);
        }
        let loopback = host.eq_ignore_ascii_case("localhost")
            || host.parse::<Ipv4Addr>().is_ok_and(|ip| ip.is_loopback());
        (loopback, port)
    };
    if let Some(port) = port
        && (!port.chars().all(|c| c.is_ascii_digit()) || port.parse::<u16>().is_err())
    {
        return Err(MALFORMED);
    }
    if scheme == "http" && !loopback {
        return Err("must use https unless it points to this computer");
    }
    Ok(())
}
