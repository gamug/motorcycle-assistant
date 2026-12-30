//! The in-memory key store.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use ecta_core::{ApiKey, KeyError, KeyName, KeyStore};

/// Keys held in memory.
#[derive(Debug, Default)]
pub struct MemoryKeyStore {
    keys: Mutex<BTreeMap<KeyName, ApiKey>>,
    failing: bool,
}

impl MemoryKeyStore {
    /// A store that answers every call with [`KeyError::Backend`].
    pub fn failing() -> Self {
        Self {
            failing: true,
            ..Self::default()
        }
    }

    fn keys(&self) -> Result<MutexGuard<'_, BTreeMap<KeyName, ApiKey>>, KeyError> {
        if self.failing {
            return Err(KeyError::Backend("keys.unavailable"));
        }
        Ok(self
            .keys
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()))
    }
}

impl KeyStore for MemoryKeyStore {
    async fn get(&self, name: KeyName) -> Result<Option<ApiKey>, KeyError> {
        Ok(self.keys()?.get(&name).cloned())
    }

    async fn set(&self, name: KeyName, key: &ApiKey) -> Result<(), KeyError> {
        self.keys()?.insert(name, key.clone());
        Ok(())
    }

    async fn remove(&self, name: KeyName) -> Result<bool, KeyError> {
        Ok(self.keys()?.remove(&name).is_some())
    }
}
