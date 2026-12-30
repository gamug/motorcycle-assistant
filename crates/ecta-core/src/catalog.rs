//! The motorcycle catalog (`adr-017`): one versioned JSON file, loaded and checked as a whole.
//! This module reads no files; each program passes the text it was built with.

mod normalize;
mod resolve;

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::marker::PhantomData;

use serde::de::value::MapAccessDeserializer;
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use normalize::{Group, normalize, split};
pub use resolve::{ChoiceReason, Resolution};

/// The only layout of the file that can be read.
const SCHEMA: u64 = 1;

/// A brand and model name of the old list of manuals.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub brand: String,
    pub model: String,
}

/// One motorcycle.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub id: String,
    pub brand: String,
    pub model: String,
    /// Other full names of the model.
    pub aliases: Vec<String>,
    /// The names of the old list that stand for this motorcycle.
    #[serde(deserialize_with = "objects")]
    pub sources: Vec<Source>,
}

/// A catalog that passed every check.
#[derive(Debug, Clone)]
pub struct Catalog {
    /// In the order of the file.
    entries: Vec<Entry>,
    /// The position of each ID in `entries`.
    positions: HashMap<String, usize>,
    /// What resolution looks names up in.
    index: resolve::Index,
}

/// Why a catalog was refused. An entry is named by its ID, or by its position, such as `#3`,
/// when it has none.
#[derive(Debug, thiserror::Error)]
pub enum CatalogError {
    #[error(
        "the catalog is not in its format{}: {cause}",
        .entry.as_ref().map(|entry| format!(" at entry {entry}")).unwrap_or_default()
    )]
    Format {
        entry: Option<String>,
        /// Says the line and column. It is part of the message and not a `source()`.
        cause: serde_json::Error,
    },
    #[error("the catalog has schema {0}, and only schema {SCHEMA} can be read")]
    Schema(u64),
    #[error("catalog entry {entry} has an empty {field}")]
    EmptyText { entry: String, field: &'static str },
    #[error("catalog ID {0} appears more than once")]
    DuplicateId(String),
    #[error("catalog entry {0} holds the same source twice")]
    DuplicateSource(String),
    #[error("catalog entries {first} and {second} have the same name or alias")]
    DuplicateName { first: String, second: String },
}

/// Read before the rest, so that a file of a later schema is reported as that.
#[derive(Deserialize)]
struct Header {
    schema: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(rename = "schema")]
    _schema: u64,
    #[serde(rename = "version")]
    _version: u32,
    #[serde(deserialize_with = "objects")]
    entries: Vec<Entry>,
}

/// A value written as a JSON object. A derived structure would also accept an array of its values
/// in order, which is not the format.
struct Object<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ObjectVisitor<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for ObjectVisitor<T> {
            type Value = Object<T>;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON object")
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Object<T>, A::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(Object)
            }
        }

        deserializer.deserialize_map(ObjectVisitor(PhantomData))
    }
}

/// A list of [`Object`]s.
fn objects<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Vec<T>, D::Error> {
    let objects = Vec::<Object<T>>::deserialize(deserializer)?;
    Ok(objects.into_iter().map(|Object(value)| value).collect())
}

impl Catalog {
    /// Loads the text of a catalog file, refusing it as a whole if any part of it is wrong.
    pub fn from_json(text: &str) -> Result<Self, CatalogError> {
        let format = |cause| CatalogError::Format { entry: None, cause };
        let Object(header) = serde_json::from_str::<Object<Header>>(text).map_err(format)?;
        if header.schema != SCHEMA {
            return Err(CatalogError::Schema(header.schema));
        }
        let Object(file) =
            serde_json::from_str::<Object<File>>(text).map_err(|cause| CatalogError::Format {
                entry: entry_out_of_format(text),
                cause,
            })?;

        let mut positions = HashMap::new();
        // The entry that has each full name. Brands play no part.
        let mut names: HashMap<Vec<Group>, usize> = HashMap::new();
        for (position, entry) in file.entries.iter().enumerate() {
            check_texts(entry, position)?;
            let mut sources = HashSet::new();
            if !entry.sources.iter().all(|source| sources.insert(source)) {
                return Err(CatalogError::DuplicateSource(entry.id.clone()));
            }
            if positions.insert(entry.id.clone(), position).is_some() {
                return Err(CatalogError::DuplicateId(entry.id.clone()));
            }
            for name in std::iter::once(&entry.model).chain(&entry.aliases) {
                let first = *names.entry(name_groups(name)).or_insert(position);
                if first != position {
                    return Err(CatalogError::DuplicateName {
                        first: file.entries[first].id.clone(),
                        second: entry.id.clone(),
                    });
                }
            }
        }
        Ok(Self {
            index: resolve::Index::new(&file.entries),
            entries: file.entries,
            positions,
        })
    }

    /// The entry with this ID.
    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.positions
            .get(id)
            .map(|&position| &self.entries[position])
    }

    /// Every entry, in the order of the file.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
}

/// A name as rules 1 and 3 leave it.
fn name_groups(name: &str) -> Vec<Group> {
    split(&normalize(name))
}

fn check_texts(entry: &Entry, position: usize) -> Result<(), CatalogError> {
    let aliases = entry.aliases.iter().map(|alias| ("alias", alias));
    let sources = entry.sources.iter().flat_map(|source| {
        [
            ("source brand", &source.brand),
            ("source model", &source.model),
        ]
    });
    let empty = [
        ("id", &entry.id),
        ("brand", &entry.brand),
        ("model", &entry.model),
    ]
    .into_iter()
    .chain(aliases)
    .chain(sources)
    .find(|(_, text)| text.trim().is_empty());
    match empty {
        Some((field, _)) => Err(CatalogError::EmptyText {
            entry: label(&entry.id, position),
            field,
        }),
        None => Ok(()),
    }
}

/// How an error names an entry.
fn label(id: &str, position: usize) -> String {
    if id.trim().is_empty() {
        format!("#{}", position + 1)
    } else {
        id.to_owned()
    }
}

/// The first entry that is not in the format, to name it in the error.
fn entry_out_of_format(text: &str) -> Option<String> {
    let file: Value = serde_json::from_str(text).ok()?;
    let (position, entry) = file
        .get("entries")?
        .as_array()?
        .iter()
        .enumerate()
        .find(|(_, entry)| Object::<Entry>::deserialize(*entry).is_err())?;
    let id = entry.get("id").and_then(Value::as_str).unwrap_or_default();
    Some(label(id, position))
}
