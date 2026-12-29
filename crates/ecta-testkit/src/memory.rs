use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard};

use ecta_core::{
    IndexSettings, Manual, ManualId, Match, Passage, PassageId, PassageStore, Scope, StoreError,
    VectorSearch, rank,
};

/// Storage that lives as long as the value. Every write either happens whole or not at all.
#[derive(Debug, Default)]
pub struct MemoryStore {
    index: Mutex<Index>,
}

#[derive(Debug, Default)]
struct Index {
    settings: Option<IndexSettings>,
    manuals: BTreeMap<ManualId, Manual>,
}

impl MemoryStore {
    // A write changes the index only after every check, so a panic cannot leave it half written.
    fn index(&self) -> MutexGuard<'_, Index> {
        self.index
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl PassageStore for MemoryStore {
    async fn replace_manual(
        &self,
        settings: &IndexSettings,
        manual: &Manual,
    ) -> Result<(), StoreError> {
        settings.check_manual(manual)?;
        let mut index = self.index();
        if let Some(stored) = &index.settings {
            settings.check_stored(stored)?;
        }
        let mut places = BTreeSet::new();
        if !manual
            .passages
            .iter()
            .all(|passage| places.insert((passage.page, passage.chunk)))
        {
            return Err(StoreError::DuplicatePassage);
        }
        index.settings = Some(settings.clone());
        index.manuals.insert(manual.id.clone(), manual.clone());
        Ok(())
    }

    async fn remove_manual(&self, id: &ManualId) -> Result<bool, StoreError> {
        Ok(self.index().manuals.remove(id).is_some())
    }

    async fn passage(&self, id: &PassageId) -> Result<Option<Passage>, StoreError> {
        let index = self.index();
        let found = index.manuals.get(&id.manual).and_then(|manual| {
            manual
                .passages
                .iter()
                .find(|passage| (passage.page, passage.chunk) == (id.page, id.chunk))
        });
        Ok(found.map(|passage| Passage {
            id: id.clone(),
            text: passage.text.clone(),
            ocr: passage.ocr,
        }))
    }
}

impl VectorSearch for MemoryStore {
    async fn search(
        &self,
        settings: &IndexSettings,
        vector: &[f32],
        scope: &Scope,
        limit: usize,
    ) -> Result<Vec<Match>, StoreError> {
        settings.check_vector(vector)?;
        let index = self.index();
        if let Some(stored) = &index.settings {
            settings.check_stored(stored)?;
        }
        let in_scope = |manual: &&Manual| {
            manual.general
                || matches!(scope, Scope::CatalogEntry(entry) if manual.motorcycles.contains(entry))
        };
        let candidates = index.manuals.values().filter(in_scope).flat_map(|manual| {
            manual.passages.iter().map(|passage| {
                let id = PassageId {
                    manual: manual.id.clone(),
                    page: passage.page,
                    chunk: passage.chunk,
                };
                (id, passage.vector.clone())
            })
        });
        Ok(rank(vector, candidates, limit))
    }
}
