//! The environment source. Every key and file here is invented: no test reads the real `.env`
//! or the real environment.

use std::ffi::OsString;
use std::fs;

use ecta_core::{ApiKey, KeyError, KeyName, KeyStore};
use ecta_dev_env::EnvKeyStore;
use tempfile::TempDir;

/// A store over a `.env` with the given text and an environment with the given key.
fn store(env_file: Option<&str>, environment: Option<&str>) -> EnvKeyStore {
    let folder = TempDir::new().expect("a folder");
    let path = folder.path().join(".env");
    if let Some(text) = env_file {
        fs::write(&path, text).expect("written");
    }
    EnvKeyStore::load_from(&path, |name| {
        assert_eq!(name, "LLM_API_KEY");
        environment.map(OsString::from)
    })
}

async fn found(store: &EnvKeyStore) -> Result<Option<String>, KeyError> {
    let key = store.get(KeyName::Llm).await?;
    Ok(key.map(|key| key.expose().to_owned()))
}

#[tokio::test]
async fn a_key_set_in_the_file_or_the_environment_is_returned() {
    let some = |key: &str| Ok(Some(key.to_owned()));
    let file = "OTHER=1\nLLM_API_KEY=invented-file-key\n";
    assert_eq!(
        found(&store(Some(file), None)).await,
        some("invented-file-key")
    );
    // Some Windows editors start a file with a byte order mark.
    let marked = "\u{feff}LLM_API_KEY=invented-marked-key\n";
    assert_eq!(
        found(&store(Some(marked), None)).await,
        some("invented-marked-key")
    );
    let quoted = "LLM_API_KEY=\"invented-quoted-key\"\r\n";
    assert_eq!(
        found(&store(Some(quoted), None)).await,
        some("invented-quoted-key")
    );
    assert_eq!(
        found(&store(None, Some("invented-env-key"))).await,
        some("invented-env-key")
    );
    // The environment comes first, unless it is empty.
    assert_eq!(
        found(&store(Some(file), Some("invented-env-key"))).await,
        some("invented-env-key")
    );
    assert_eq!(
        found(&store(Some(file), Some(""))).await,
        some("invented-file-key")
    );
}

#[tokio::test]
async fn a_missing_key_is_reported_as_none() {
    for file in [None, Some(""), Some("OTHER=1\n"), Some("LLM_API_KEY=\n")] {
        assert_eq!(found(&store(file, None)).await, Ok(None), "{file:?}");
    }
}

#[tokio::test]
async fn it_refuses_to_write() {
    let store = store(Some("LLM_API_KEY=invented-file-key\n"), None);
    let key = ApiKey::new("invented-other-key").expect("a valid key");
    assert_eq!(store.set(KeyName::Llm, &key).await, Err(KeyError::ReadOnly));
    assert_eq!(store.remove(KeyName::Llm).await, Err(KeyError::ReadOnly));
    assert_eq!(
        found(&store).await,
        Ok(Some("invented-file-key".to_owned()))
    );
}

#[tokio::test]
async fn no_key_appears_in_debug_or_error_text() {
    let good = store(Some("LLM_API_KEY=invented-zebrawood\n"), None);
    let shown = format!("{good:?}");
    assert!(!shown.contains("zebrawood"), "{shown}");

    for (file, environment) in [
        (Some("LLM_API_KEY=\"invented zebrawood\"\n"), None),
        (Some("LLM_API_KEY=invented zebrawood\n"), None),
        (Some("LLM_API_KEY=\"invented-zebrawood\n"), None),
        (None, Some("invented zebrawood")),
    ] {
        let store = store(file, environment);
        let error = found(&store).await.expect_err("unusable");
        assert!(matches!(error, KeyError::Invalid(_)), "{error:?}");
        let shown = format!("{error} {error:?} {store:?}");
        assert!(!shown.contains("zebrawood"), "{shown}");
    }
}

#[tokio::test]
async fn a_bad_line_elsewhere_does_not_hide_the_key() {
    let file = "AGENT_NAME=two words\nLLM_API_KEY=invented-file-key\n";
    assert_eq!(
        found(&store(Some(file), None)).await,
        Ok(Some("invented-file-key".to_owned()))
    );
}

#[tokio::test]
async fn a_file_that_cannot_be_read_is_an_error() {
    let folder = TempDir::new().expect("a folder");
    // A folder where the file should be.
    let store = EnvKeyStore::load_from(folder.path(), |_| None);
    assert!(matches!(found(&store).await, Err(KeyError::Invalid(_))));
}
