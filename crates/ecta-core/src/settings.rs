//! Typed application settings, validated when loaded.
//!
//! No error repeats any text of the input, neither a value nor a name, so a key pasted into the
//! wrong place cannot reach a message or a log. The only names an error holds are those of the
//! settings below.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::Path;

use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use serde_json::Value;
use serde_json::error::Category;

const LLM_URL: &str = "LLM_URL";
const LLM_MODEL: &str = "LLM_MODEL";
const LLM_THINKING: &str = "LLM_THINKING";

const DEFAULT_LLM_URL: &str = "https://api.deepseek.com";
const DEFAULT_LLM_MODEL: &str = "deepseek-flash";

/// Why settings were refused.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("setting {field} {reason}")]
    Invalid {
        field: &'static str,
        reason: &'static str,
    },
    #[error("the settings file is not valid JSON (line {line}, column {column})")]
    Syntax { line: usize, column: usize },
    #[error(
        "the settings file holds an unknown name; the settings are LLM_URL, LLM_MODEL and LLM_THINKING"
    )]
    UnknownName,
    #[error("the settings file must hold one JSON object")]
    NotAnObject,
    #[error("cannot read the settings file: {0}")]
    Unreadable(io::ErrorKind),
}

// `field` is `'static` so that a name read from the input cannot be put into an error.
fn invalid(field: &'static str, reason: &'static str) -> SettingsError {
    SettingsError::Invalid { field, reason }
}

/// The names and values of a JSON object in file order, keeping a name that appears twice.
struct Fields(Vec<(String, Value)>);

impl<'de> Deserialize<'de> for Fields {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct FieldsVisitor;

        impl<'de> Visitor<'de> for FieldsVisitor {
            type Value = Fields;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON object")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Fields, A::Error> {
                let mut fields = Vec::new();
                while let Some(field) = map.next_entry()? {
                    fields.push(field);
                }
                Ok(Fields(fields))
            }
        }

        deserializer.deserialize_map(FieldsVisitor)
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
        // Only the position of a parse error is kept: its text could repeat the input.
        let Fields(fields) =
            serde_json::from_str(json).map_err(|error| match error.classify() {
                // Any value is accepted inside the object, so only the outer type can be wrong.
                Category::Data => SettingsError::NotAnObject,
                _ => SettingsError::Syntax {
                    line: error.line(),
                    column: error.column(),
                },
            })?;

        let (mut url, mut model, mut thinking) = (None, None, None);
        for (name, value) in &fields {
            match name.as_str() {
                LLM_URL => once(LLM_URL, &mut url, text(LLM_URL, value)?)?,
                LLM_MODEL => once(LLM_MODEL, &mut model, text(LLM_MODEL, value)?)?,
                LLM_THINKING => {
                    let flag = value.as_bool();
                    let flag =
                        flag.ok_or_else(|| invalid(LLM_THINKING, "must be true or false"))?;
                    once(LLM_THINKING, &mut thinking, flag)?;
                }
                _ => return Err(SettingsError::UnknownName),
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

fn once<T>(field: &'static str, slot: &mut Option<T>, value: T) -> Result<(), SettingsError> {
    match slot.replace(value) {
        None => Ok(()),
        Some(_) => Err(invalid(field, "is given more than once")),
    }
}

fn text<'a>(field: &'static str, value: &'a Value) -> Result<&'a str, SettingsError> {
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
        && (!port.chars().all(|c| c.is_ascii_digit()) || !matches!(port.parse::<u16>(), Ok(1..)))
    {
        return Err(MALFORMED);
    }
    if scheme == "http" && !loopback {
        return Err("must use https unless it points to this computer");
    }
    Ok(())
}
