//! Where this build keeps the provider keys (`adr-012`, `adr-014`).

use ecta_core::KeyError;
// A development run does not use the adapter, and Cargo cannot leave a dependency out by a feature.
#[cfg(feature = "dev-env")]
use ecta_keys_windows as _;

/// Windows Credential Manager: every build but a development run.
#[cfg(not(feature = "dev-env"))]
pub type AppKeyStore = ecta_keys_windows::WindowsKeyStore;

/// The environment and `.env`, which cannot be written: development runs only.
#[cfg(feature = "dev-env")]
pub type AppKeyStore = ecta_dev_env::EnvKeyStore;

pub fn key_store() -> Result<AppKeyStore, KeyError> {
    #[cfg(not(feature = "dev-env"))]
    let store = AppKeyStore::new();
    #[cfg(feature = "dev-env")]
    let store = Ok(AppKeyStore::load());
    store
}
