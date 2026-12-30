//! What the adapter logs, with a subscriber that takes everything, also what `sqlx` would say.
//! In its own file, because that subscriber is for the whole test process. All text is invented.

use std::collections::BTreeSet;
use std::io;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use ecta_core::{
    IndexSettings, Manual, ManualId, NewPassage, PassageStore, Scope, StoreError, VectorSearch,
};
use ecta_resilience::Policy;
use ecta_storage_sqlite::{SqliteLimits, SqliteStore};
use sqlx::{ConnectOptions, Connection, SqliteConnection, sqlite::SqliteConnectOptions};

static LOG: Mutex<Vec<u8>> = Mutex::new(Vec::new());

struct Shared;

impl io::Write for Shared {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        LOG.lock().expect("the log").extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn manual(chunks: &[u32], vector: Vec<f32>) -> Manual {
    Manual {
        id: ManualId::new("a".repeat(64)).expect("a valid ID"),
        file: "zebrawood-file.pdf".to_owned(),
        general: true,
        motorcycles: BTreeSet::from(["zebrawood-entry".to_owned()]),
        passages: chunks
            .iter()
            .map(|chunk| NewPassage {
                page: 1,
                chunk: *chunk,
                text: "zebrawood text".to_owned(),
                ocr: false,
                vector: vector.clone(),
            })
            .collect(),
    }
}

async fn raw(path: &Path, sql: &'static str, connection: &mut Option<SqliteConnection>) {
    if connection.is_none() {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .disable_statement_logging();
        *connection = Some(
            SqliteConnection::connect_with(&options)
                .await
                .expect("opens"),
        );
    }
    sqlx::query(sql)
        .execute(connection.as_mut().expect("connected"))
        .await
        .expect("runs");
}

#[tokio::test]
async fn failures_are_logged_and_no_log_holds_text_names_or_statements() {
    tracing_subscriber::fmt()
        .with_writer(|| Shared)
        .with_max_level(tracing::Level::TRACE)
        .with_ansi(false)
        .init();
    let folder = tempfile::Builder::new()
        .prefix("zebrawood-folder")
        .tempdir()
        .expect("a temporary folder");
    let path = folder.path().join("ecta.db");
    let limits = SqliteLimits {
        policy: Policy {
            first_wait: Duration::from_millis(1),
            ..SqliteLimits::default().policy
        },
        busy_wait: Duration::from_millis(10),
        ..SqliteLimits::default()
    };
    let store = SqliteStore::open_with(&path, limits).await.expect("opens");
    let settings = IndexSettings {
        embedding_model: "zebrawood-model".to_owned(),
        dimensions: 2,
        quantization: "float32".to_owned(),
    };
    let mut other = None;

    store
        .replace_manual(&settings, &manual(&[0], vec![1.0, 0.0]))
        .await
        .expect("writes");
    let duplicate = store
        .replace_manual(&settings, &manual(&[0, 0], vec![1.0, 0.0]))
        .await;
    assert!(matches!(duplicate, Err(StoreError::DuplicatePassage)));
    let invalid = store
        .replace_manual(&settings, &manual(&[0], vec![0.0, 0.0]))
        .await;
    assert!(matches!(invalid, Err(StoreError::InvalidInput(_))));
    let invalid = store.search(&settings, &[0.0], &Scope::General, 1).await;
    assert!(matches!(invalid, Err(StoreError::InvalidInput(_))));
    let changed = IndexSettings {
        embedding_model: "zebrawood-other".to_owned(),
        ..settings.clone()
    };
    let mismatch = store
        .search(&changed, &[1.0, 0.0], &Scope::General, 1)
        .await;
    assert!(matches!(mismatch, Err(StoreError::SettingsMismatch { .. })));

    // A database error whose own message holds text.
    raw(
        &path,
        "CREATE TRIGGER fail BEFORE INSERT ON passage_vector
         BEGIN SELECT RAISE(ABORT, 'zebrawood failure'); END",
        &mut other,
    )
    .await;
    let failed = store
        .replace_manual(&settings, &manual(&[0], vec![1.0, 0.0]))
        .await;
    assert!(matches!(failed, Err(StoreError::Backend(_))));
    raw(&path, "UPDATE passage_vector SET data = x'00'", &mut other).await;
    let damaged = store
        .search(&settings, &[1.0, 0.0], &Scope::General, 1)
        .await;
    assert!(matches!(damaged, Err(StoreError::Backend(_))));
    raw(&path, "BEGIN EXCLUSIVE", &mut other).await;
    let busy = store.remove_manual(&manual(&[], Vec::new()).id).await;
    assert!(matches!(busy, Err(StoreError::Timeout)));

    let log = String::from_utf8(LOG.lock().expect("the log").clone()).expect("UTF-8");
    for expected in [
        "operation=\"storage.replace_manual\" code=\"storage.duplicate_passage\"",
        "operation=\"storage.replace_manual\" code=\"storage.invalid_input\"",
        "operation=\"storage.search\" code=\"storage.invalid_input\"",
        "operation=\"storage.search\" code=\"storage.settings_mismatch\"",
        "operation=\"storage.replace_manual\" code=\"storage.constraint\" result_code=",
        "operation=\"storage.search\" code=\"storage.damaged_vector\"",
        "operation=\"storage.remove_manual\" code=\"storage.busy\" result_code=5",
    ] {
        assert!(log.contains(expected), "no {expected} in {log}");
    }
    for forbidden in [
        "zebrawood",
        "SELECT",
        "INSERT",
        "PRAGMA",
        "BEGIN",
        "db.statement",
        "aaaaaaaa",
        "1.0, 0.0",
    ] {
        assert!(!log.contains(forbidden), "{forbidden} in {log}");
    }
}
