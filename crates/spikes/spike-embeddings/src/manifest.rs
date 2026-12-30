//! The files of the pinned model checkpoint, with their sizes and SHA-256 (adr-013).

use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const REVISION: &str = "614241f622f53c4eeff9890bdc4f31cfecc418b3";
const BASE_URL: &str = "https://huggingface.co/intfloat/multilingual-e5-small";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelFile {
    /// Relative to the revision, with `/`.
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub base_url: String,
    pub revision: String,
    pub files: Vec<ModelFile>,
}

impl Manifest {
    /// What the ONNX export needs: the graph, the tokenizer and its settings.
    pub fn pinned() -> Self {
        let files = PINNED
            .iter()
            .map(|&(path, size, sha256)| ModelFile {
                path: path.to_owned(),
                size,
                sha256: sha256.to_owned(),
            })
            .collect();
        Self {
            base_url: BASE_URL.to_owned(),
            revision: REVISION.to_owned(),
            files,
        }
    }

    /// Another manifest from a file, for a run against a local server.
    pub fn read(path: &Path) -> Result<Self, String> {
        let bytes = fs::read(path).map_err(|e| format!("reading the manifest ({})", e.kind()))?;
        let manifest: Self = serde_json::from_slice(&bytes)
            .map_err(|_| "reading the manifest (not valid)".to_owned())?;
        // Both become paths under the model folder.
        let revision = &manifest.revision;
        let stays = !revision.contains(['/', '\\'])
            && stays_inside(revision)
            && manifest.files.iter().all(|file| stays_inside(&file.path));
        if !stays {
            return Err("reading the manifest (a path leaves the model folder)".to_owned());
        }
        Ok(manifest)
    }

    /// The folder of this revision under the model folder.
    pub fn folder(&self, model: &Path) -> PathBuf {
        model.join(&self.revision)
    }
}

/// Whether a path is relative and only goes down.
fn stays_inside(path: &str) -> bool {
    !path.is_empty()
        && Path::new(path)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
}

/// Path, size and SHA-256 at [`REVISION`].
const PINNED: [(&str, u64, &str); 5] = [
    (
        "onnx/model.onnx",
        470_268_510,
        "ca456c06b3a9505ddfd9131408916dd79290368331e7d76bb621f1cba6bc8665",
    ),
    (
        "onnx/tokenizer.json",
        17_082_730,
        "0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39",
    ),
    (
        "onnx/config.json",
        653,
        "bbb7c1333fc4b3e27fbc9cd5d2070aabcc1d4dfb99917c3633e772f97545a6b6",
    ),
    (
        "onnx/special_tokens_map.json",
        167,
        "d05497f1da52c5e09554c0cd874037a083e1dc1b9cfd48034d1c717f1afc07a7",
    ),
    (
        "onnx/tokenizer_config.json",
        443,
        "a1d6bc8734a6f635dc158508bef000f8e2e5a759c7d92f984b2c86e5ff53425b",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The five files of the ONNX export at the approved revision, about 490 MB (adr-013).
    #[test]
    fn the_pinned_manifest_names_the_onnx_export_of_the_approved_revision() {
        let pinned = Manifest::pinned();
        assert_eq!(pinned.revision, "614241f622f53c4eeff9890bdc4f31cfecc418b3");
        let paths: Vec<&str> = pinned.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "onnx/model.onnx",
                "onnx/tokenizer.json",
                "onnx/config.json",
                "onnx/special_tokens_map.json",
                "onnx/tokenizer_config.json",
            ]
        );
        assert_eq!(
            pinned.files.iter().map(|f| f.size).sum::<u64>(),
            487_352_503
        );
        for file in &pinned.files {
            assert!(
                file.sha256.len() == 64 && file.sha256.bytes().all(|b| b.is_ascii_hexdigit()),
                "{}",
                file.path
            );
        }
        assert!(pinned.base_url.starts_with("https://"));
    }
}
