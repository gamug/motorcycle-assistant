//! Domain types of Ecta. This crate depends on no database, UI or HTTP library.

mod catalog;
mod keys;
mod settings;
mod storage;

pub use catalog::{Catalog, CatalogError, ChoiceReason, Entry, Resolution, Source};
pub use keys::{ApiKey, ChosenKey, KeyError, KeyName, KeySource, KeyStore, choose_llm_key};
pub use settings::{Settings, SettingsError};
pub use storage::{
    IndexSettings, Manual, ManualId, Match, NewPassage, Passage, PassageId, PassageStore, Scope,
    StoreError, VectorSearch, rank,
};
