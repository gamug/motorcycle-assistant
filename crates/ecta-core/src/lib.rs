//! Domain types of Ecta. This crate depends on no database, UI or HTTP library.

mod settings;
mod storage;

pub use settings::{Settings, SettingsError};
pub use storage::{
    IndexSettings, Manual, ManualId, Match, NewPassage, Passage, PassageId, PassageStore, Scope,
    StoreError, VectorSearch, rank,
};
