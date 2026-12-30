//! The ledger of every call to the provider. An attempt is saved with its worst cost before it is
//! sent, and only its real cost replaces that. Nothing here removes an entry: no restart and no
//! changed setting can give calls back.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use ecta_progress::write_atomic;
use serde::{Deserialize, Serialize};

/// The approval of TASK-027: at most this many calls, retries included, and this much money.
pub const MAX_CALLS: usize = 30;
/// 1 USD, in billionths.
pub const MAX_NANO_USD: u64 = 1_000_000_000;

#[derive(Debug)]
pub enum Refusal {
    /// Another run holds the ledger.
    Busy,
    Damaged,
    /// There was one and it is not there.
    Missing,
    Calls,
    Cost,
    Write,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry {
    unit: String,
    worst_nano_usd: u64,
    /// Unknown for an attempt that was interrupted or broke off: the worst cost stands.
    real_nano_usd: Option<u64>,
}

#[derive(Debug)]
pub struct Ledger {
    path: PathBuf,
    entries: Vec<Entry>,
    _lock: File,
}

impl Ledger {
    /// Opens the ledger and holds it until dropped. A file that does not exist is empty.
    pub fn open(path: &Path) -> Result<Self, Refusal> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(|_| Refusal::Write)?;
        }
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path.with_extension("lock"))
            .map_err(|_| Refusal::Write)?;
        if lock.try_lock().is_err() {
            return Err(Refusal::Busy);
        }
        let entries = match fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| Refusal::Damaged)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                if was_used(path) {
                    return Err(Refusal::Missing);
                }
                Vec::new()
            }
            Err(_) => return Err(Refusal::Damaged),
        };
        Ok(Self {
            path: path.to_owned(),
            entries,
            _lock: lock,
        })
    }

    /// Records an attempt that is about to be sent. It returns the entry to settle. Refused, or
    /// not saved, the attempt must not be sent.
    pub fn reserve(&mut self, unit: &str, worst_nano_usd: u64) -> Result<usize, Refusal> {
        if self.entries.len() >= MAX_CALLS {
            return Err(Refusal::Calls);
        }
        if self.spent().saturating_add(worst_nano_usd) > MAX_NANO_USD {
            return Err(Refusal::Cost);
        }
        self.entries.push(Entry {
            unit: unit.to_owned(),
            worst_nano_usd,
            real_nano_usd: None,
        });
        if self.save().is_err() {
            self.entries.pop();
            return Err(Refusal::Write);
        }
        // Left beside the ledger once it holds a call, so that its removal is seen.
        let mark = mark(&self.path);
        if !mark.exists() && write_atomic(&mark, b"a ledger was started here\n").is_err() {
            return Err(Refusal::Write);
        }
        Ok(self.entries.len() - 1)
    }

    pub fn settle(&mut self, entry: usize, real_nano_usd: u64) -> Result<(), Refusal> {
        if let Some(entry) = self.entries.get_mut(entry) {
            entry.real_nano_usd = Some(real_nano_usd);
        }
        self.save().map_err(|_| Refusal::Write)
    }

    pub fn calls(&self) -> usize {
        self.entries.len()
    }

    /// The cost so far, at most: an unsettled attempt counts at its worst.
    pub fn spent(&self) -> u64 {
        self.entries
            .iter()
            .map(|entry| entry.real_nano_usd.unwrap_or(entry.worst_nano_usd))
            .fold(0, u64::saturating_add)
    }

    fn save(&self) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(&self.entries).map_err(io::Error::other)?;
        write_atomic(&self.path, &bytes)
    }
}

fn mark(path: &Path) -> PathBuf {
    path.with_extension("used")
}

/// Whether any run under the folder has a saved result.
pub fn has_results(folder: &Path) -> bool {
    let entries = |folder: &Path| fs::read_dir(folder).into_iter().flatten().flatten();
    entries(&folder.join("runs")).any(|run| entries(&run.path().join("units")).next().is_some())
}

/// Whether there was a ledger here: it left its mark, or results are saved beside it.
fn was_used(path: &Path) -> bool {
    mark(path).exists() || path.parent().is_some_and(has_results)
}

/// The calls of a ledger and their cost at most, without holding it. `None` if it is damaged, or
/// missing where there was one.
pub fn totals(path: &Path) -> Option<(usize, u64)> {
    let entries: Vec<Entry> = match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).ok()?,
        Err(error) if error.kind() == io::ErrorKind::NotFound && !was_used(path) => Vec::new(),
        Err(_) => return None,
    };
    let spent = entries
        .iter()
        .map(|entry| entry.real_nano_usd.unwrap_or(entry.worst_nano_usd))
        .fold(0, u64::saturating_add);
    Some((entries.len(), spent))
}

/// Whether the address is a server on this computer, which is only ever a test server.
pub fn is_local(url: &str) -> bool {
    ["http://127.0.0.1:", "http://localhost:", "http://[::1]:"]
        .iter()
        .filter_map(|start| url.strip_prefix(start))
        // A port and nothing else: no user name or longer host name can hide another computer.
        .any(|port| !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()))
}

/// Where the ledger is. For the provider it is fixed in the repository, whatever the working or
/// data folder, so that no option leads around the limit. A test server has its own.
pub fn path(url: &str, data: &Path, repository: &Path) -> PathBuf {
    if is_local(url) {
        data.join("ledger.json")
    } else {
        repository.join("data/spike-llm/ledger.json")
    }
}
