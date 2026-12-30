//! The provider keys: the type that holds one, the store every crate reads and writes keys
//! through (`adr-012`), and the rule that chooses between a saved key and a default (`adr-014`).
//!
//! No error holds any part of a key, and a key shows none of itself in `Debug`.

use std::fmt;
use std::future::Future;

use zeroize::Zeroizing;

use crate::Settings;

/// The keys Ecta keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyName {
    /// The key of the LLM service.
    Llm,
}

impl KeyName {
    /// A stable name, used by the stores that keep keys by name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Llm => "llm-api-key",
        }
    }
}

/// Why a key could not be read, saved or removed. The reason is fixed text of the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum KeyError {
    #[error("this key store is read-only")]
    ReadOnly,
    #[error("the key is not valid: {0}")]
    Invalid(&'static str),
    #[error("the key store failed ({0})")]
    Backend(&'static str),
}

/// The longest key, in UTF-16 units: a Windows credential holds 2,560 bytes (`adr-012`).
const LONGEST_KEY: usize = 1280;

/// A provider key. Its memory is cleared when it is dropped.
#[derive(Clone)]
pub struct ApiKey(Zeroizing<String>);

impl ApiKey {
    /// Refuses a key that no provider would accept as it is: an empty one, one with spaces or
    /// control characters, or one too long to be saved.
    pub fn new(key: impl Into<String>) -> Result<Self, KeyError> {
        let key = Zeroizing::new(key.into());
        if key.is_empty() {
            return Err(KeyError::Invalid("it is empty"));
        }
        if key.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(KeyError::Invalid("it holds spaces or control characters"));
        }
        if key.encode_utf16().count() > LONGEST_KEY {
            return Err(KeyError::Invalid("it is too long"));
        }
        Ok(Self(key))
    }

    /// The key itself, to send it to its provider or to save it.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ApiKey(hidden)")
    }
}

/// Where keys are kept.
pub trait KeyStore {
    /// The key saved under the name, if there is one.
    fn get(&self, name: KeyName) -> impl Future<Output = Result<Option<ApiKey>, KeyError>> + Send;

    /// Saves the key, replacing the one saved before.
    fn set(&self, name: KeyName, key: &ApiKey)
    -> impl Future<Output = Result<(), KeyError>> + Send;

    /// Removes the key. Says whether there was one.
    fn remove(&self, name: KeyName) -> impl Future<Output = Result<bool, KeyError>> + Send;
}

/// Which key was chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeySource {
    /// The one the user saved.
    Saved,
    /// The one the build carries.
    Default,
}

/// The key to send to the LLM service.
#[derive(Debug, Clone)]
pub struct ChosenKey {
    pub key: ApiKey,
    pub source: KeySource,
}

/// The saved LLM key, otherwise the default, or none.
///
/// The default is given only for the address it belongs to. A store that cannot be read is an
/// error, never a reason to use the default. Nothing here takes the provider's answer, so a saved
/// key that was rejected stays the chosen one.
pub async fn choose_llm_key(
    store: &impl KeyStore,
    default: Option<&ApiKey>,
    settings: &Settings,
) -> Result<Option<ChosenKey>, KeyError> {
    if let Some(key) = store.get(KeyName::Llm).await? {
        return Ok(Some(ChosenKey {
            key,
            source: KeySource::Saved,
        }));
    }
    Ok(default
        .filter(|_| is_the_default_keys_address(settings.llm_url()))
        .map(|key| ChosenKey {
            key: key.clone(),
            source: KeySource::Default,
        }))
}

/// Whether the scheme, host and port are those of `https://api.deepseek.com`. The address comes
/// from [`Settings`], which refuses every form that could be read as another host.
fn is_the_default_keys_address(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let authority = rest.split('/').next().unwrap_or_default();
    let (host, port) = match authority.split_once(':') {
        Some((host, port)) => (host, port.parse::<u16>().ok()),
        None => (authority, Some(443)),
    };
    host == "api.deepseek.com" && port == Some(443)
}
