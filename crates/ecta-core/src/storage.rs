//! The storage interfaces of manuals, passages and vectors (`adr-005`, `adr-015`), and the rules
//! every implementation of them shares.

use std::collections::BTreeSet;
use std::future::Future;

/// The identifier of a manual: the SHA-256 of its file, as 64 lowercase hexadecimal digits.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ManualId(String);

impl ManualId {
    pub fn new(sha256: impl Into<String>) -> Result<Self, StoreError> {
        let sha256 = sha256.into();
        let hex = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
        if sha256.len() != 64 || !sha256.bytes().all(hex) {
            return Err(StoreError::InvalidInput(
                "a manual ID must be 64 lowercase hexadecimal digits",
            ));
        }
        Ok(Self(sha256))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The identifier of a passage. Passages are ordered by manual, page and chunk.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PassageId {
    pub manual: ManualId,
    pub page: u32,
    pub chunk: u32,
}

/// A manual to be written, with everything that belongs to it.
#[derive(Debug, Clone, PartialEq)]
pub struct Manual {
    pub id: ManualId,
    pub file: String,
    /// Whether it is general course material, which every motorcycle may use.
    pub general: bool,
    /// The catalog entries it covers.
    pub motorcycles: BTreeSet<String>,
    pub passages: Vec<NewPassage>,
}

/// A passage of a manual to be written, with its vector.
#[derive(Debug, Clone, PartialEq)]
pub struct NewPassage {
    pub page: u32,
    pub chunk: u32,
    pub text: String,
    /// Whether the text was read with OCR.
    pub ocr: bool,
    pub vector: Vec<f32>,
}

/// A stored passage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passage {
    pub id: PassageId,
    pub text: String,
    pub ocr: bool,
}

/// What made the vectors of an index. An index holds one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexSettings {
    pub embedding_model: String,
    pub dimensions: u32,
    pub quantization: String,
}

/// The material a search may return.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    /// General course material only.
    General,
    /// One catalog entry and the general course material.
    CatalogEntry(String),
}

/// A passage found by a search.
#[derive(Debug, Clone, PartialEq)]
pub struct Match {
    pub id: PassageId,
    /// The cosine of the angle between the passage's vector and the searched one.
    pub score: f32,
}

/// Why a storage operation failed. A failed write leaves the earlier data.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error(
        "the index was made with model {}, {} dimensions and quantization {}, not with model {}, \
         {} dimensions and quantization {}",
        stored.embedding_model, stored.dimensions, stored.quantization,
        given.embedding_model, given.dimensions, given.quantization
    )]
    SettingsMismatch {
        stored: Box<IndexSettings>,
        given: Box<IndexSettings>,
    },
    #[error("{0}")]
    InvalidInput(&'static str),
    #[error("a manual holds two passages with the same page and chunk")]
    DuplicatePassage,
    #[error("the storage did not answer in time")]
    Timeout,
    #[error("the storage is unavailable after repeated failures; try again shortly")]
    Unavailable,
    /// The `Debug` output and the source chain of this can hold the database's own message,
    /// which may quote what was stored: callers must not log them.
    #[error("the storage failed")]
    Backend(#[source] Box<dyn std::error::Error + Send + Sync>),
}

/// Stores manuals with their passages and vectors.
pub trait PassageStore {
    /// Writes a manual, replacing all that was stored under its ID, as one unit. The first write
    /// records the index settings; a later write with other settings is refused.
    fn replace_manual(
        &self,
        settings: &IndexSettings,
        manual: &Manual,
    ) -> impl Future<Output = Result<(), StoreError>> + Send;

    /// Removes a manual with its passages and vectors. Says whether it was stored.
    fn remove_manual(&self, id: &ManualId)
    -> impl Future<Output = Result<bool, StoreError>> + Send;

    fn passage(
        &self,
        id: &PassageId,
    ) -> impl Future<Output = Result<Option<Passage>, StoreError>> + Send;
}

/// Searches the stored vectors.
pub trait VectorSearch {
    /// The passages of the scope closest to the vector, at most `limit`, highest score first and
    /// ties by passage ID. Settings other than those of the index are refused.
    fn search(
        &self,
        settings: &IndexSettings,
        vector: &[f32],
        scope: &Scope,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<Match>, StoreError>> + Send;
}

impl IndexSettings {
    /// Refuses a vector that these settings cannot have made or that has no cosine.
    pub fn check_vector(&self, vector: &[f32]) -> Result<(), StoreError> {
        self.check_named()?;
        let refused = |reason| Err(StoreError::InvalidInput(reason));
        if usize::try_from(self.dimensions) != Ok(vector.len()) {
            return refused("a vector does not have the dimension count of the settings");
        }
        if !vector.iter().all(|value| value.is_finite()) {
            return refused("a vector holds a value that is not a finite number");
        }
        if vector.iter().all(|value| *value == 0.0) {
            return refused("a vector holds only zeros");
        }
        Ok(())
    }

    /// Refuses a manual that cannot be written with these settings.
    pub fn check_manual(&self, manual: &Manual) -> Result<(), StoreError> {
        self.check_named()?;
        manual
            .passages
            .iter()
            .try_for_each(|passage| self.check_vector(&passage.vector))
    }

    /// Refuses these settings when the index was made with others.
    pub fn check_stored(&self, stored: &Self) -> Result<(), StoreError> {
        if self == stored {
            return Ok(());
        }
        Err(StoreError::SettingsMismatch {
            stored: Box::new(stored.clone()),
            given: Box::new(self.clone()),
        })
    }

    fn check_named(&self) -> Result<(), StoreError> {
        if self.embedding_model.is_empty() || self.quantization.is_empty() || self.dimensions == 0 {
            return Err(StoreError::InvalidInput(
                "the index settings need a model, a dimension count and a quantization",
            ));
        }
        Ok(())
    }
}

/// Exact search: scores every candidate against the query and keeps the best `limit`.
/// The vectors must have passed [`IndexSettings::check_vector`].
pub fn rank(
    query: &[f32],
    candidates: impl IntoIterator<Item = (PassageId, Vec<f32>)>,
    limit: usize,
) -> Vec<Match> {
    let dot = |a: &[f32], b: &[f32]| -> f64 {
        a.iter()
            .zip(b)
            .map(|(a, b)| f64::from(*a) * f64::from(*b))
            .sum()
    };
    let query_length = dot(query, query).sqrt();
    let mut matches: Vec<Match> = candidates
        .into_iter()
        .map(|(id, vector)| {
            let cosine = dot(query, &vector) / (query_length * dot(&vector, &vector).sqrt());
            // Adding zero turns -0.0 into 0.0, so that the two cannot break a tie.
            let score = cosine as f32 + 0.0;
            Match { id, score }
        })
        .collect();
    matches.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| a.id.cmp(&b.id)));
    matches.truncate(limit);
    matches
}
