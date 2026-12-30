//! Spike: local embeddings with `multilingual-e5-small` through ONNX Runtime.
//!
//! `download` is the only part of this code that uses the network.

pub mod download;
pub mod embed;
pub mod invented;
pub mod manifest;

use sha2::{Digest, Sha256};

/// How a run ended when it did not finish.
#[derive(Debug)]
pub enum Stop {
    Interrupted(String),
    Failed(String),
}

pub(crate) fn hex(digest: Sha256) -> String {
    digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
