//! What only the SQLite adapter must do. All text here is invented.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ecta_core::{
    IndexSettings, Manual, ManualId, NewPassage, PassageId, PassageStore, Scope, StoreError,
    VectorSearch,
};
use ecta_storage_sqlite::SqliteStore;
use sqlx::{Connection, Row, SqliteConnection, sqlite::SqliteConnectOptions};

fn settings() -> IndexSettings {
    IndexSettings {
        embedding_model: "invented-model".to_owned(),
        dimensions: 2,
        quantization: "float32".to_owned(),
    }
}

fn manual(text: &str) -> Manual {
    Manual {
        id: ManualId::new("a".repeat(64)).expect("a valid ID"),
        file: "invented.pdf".to_owned(),
        general: true,
        motorcycles: BTreeSet::from(["entry-one".to_owned()]),
        passages: vec![NewPassage {
            page: 1,
            chunk: 0,
            text: text.to_owned(),
            ocr: true,
            vector: vec![1.5, -2.0],
        }],
    }
}

fn first_passage() -> PassageId {
    PassageId {
        manual: manual("").id,
        page: 1,
        chunk: 0,
    }
}

/// A connection that goes around the adapter.
async fn raw(path: &Path) -> SqliteConnection {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .foreign_keys(true);
    SqliteConnection::connect_with(&options)
        .await
        .expect("the database opens")
}

async fn new_store() -> (SqliteStore, tempfile::TempDir, PathBuf) {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let path = folder.path().join("ecta.db");
    let store = SqliteStore::open(&path).await.expect("opens");
    (store, folder, path)
}

async fn rows(connection: &mut SqliteConnection, table: &'static str) -> i64 {
    let sql = sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}"));
    sqlx::query_scalar(sql)
        .fetch_one(connection)
        .await
        .expect("counts")
}

async fn texts(connection: &mut SqliteConnection, sql: &'static str) -> Vec<String> {
    sqlx::query(sql)
        .fetch_all(connection)
        .await
        .expect("reads")
        .iter()
        .map(|row| row.get::<String, _>(0))
        .collect()
}

#[tokio::test]
async fn the_first_migration_creates_the_schema_of_adr_015() {
    let (_store, _folder, path) = new_store().await;
    let mut connection = raw(&path).await;

    // table.column type, whether it is NOT NULL, and its place in the primary key.
    let columns = texts(
        &mut connection,
        "SELECT printf('%s.%s %s %d %d', t.name, c.name, c.type, c.\"notnull\", c.pk)
         FROM sqlite_schema AS t, pragma_table_info(t.name) AS c
         WHERE t.type = 'table' AND t.name <> '_sqlx_migrations'
         ORDER BY t.name, c.cid",
    )
    .await;
    assert_eq!(
        columns,
        [
            "index_settings.id INTEGER 1 1",
            "index_settings.embedding_model TEXT 1 0",
            "index_settings.dimensions INTEGER 1 0",
            "index_settings.quantization TEXT 1 0",
            "manual.id TEXT 1 1",
            "manual.file TEXT 1 0",
            "manual.general INTEGER 1 0",
            "manual_motorcycle.manual_id TEXT 1 1",
            "manual_motorcycle.catalog_entry_id TEXT 1 2",
            "passage.manual_id TEXT 1 1",
            "passage.page INTEGER 1 2",
            "passage.chunk INTEGER 1 3",
            "passage.text TEXT 1 0",
            "passage.ocr INTEGER 1 0",
            "passage_vector.manual_id TEXT 1 1",
            "passage_vector.page INTEGER 1 2",
            "passage_vector.chunk INTEGER 1 3",
            "passage_vector.data BLOB 1 0",
        ]
    );

    let references = texts(
        &mut connection,
        "SELECT printf('%s.%s -> %s.%s %s', t.name, f.\"from\", f.\"table\", f.\"to\", f.on_delete)
         FROM sqlite_schema AS t, pragma_foreign_key_list(t.name) AS f
         WHERE t.type = 'table'
         ORDER BY t.name, f.seq",
    )
    .await;
    assert_eq!(
        references,
        [
            "manual_motorcycle.manual_id -> manual.id CASCADE",
            "passage.manual_id -> manual.id CASCADE",
            "passage_vector.manual_id -> passage.manual_id CASCADE",
            "passage_vector.page -> passage.page CASCADE",
            "passage_vector.chunk -> passage.chunk CASCADE",
        ]
    );

    let second_row = sqlx::query("INSERT INTO index_settings VALUES (2, 'invented', 1, 'float32')")
        .execute(&mut connection)
        .await;
    assert!(second_row.is_err(), "index_settings holds one row");
}

#[tokio::test]
async fn data_stays_after_reopening_and_vectors_are_little_endian_floats() {
    let (store, _folder, path) = new_store().await;
    store
        .replace_manual(&settings(), &manual("Invented: kept."))
        .await
        .expect("writes");
    store.close().await;

    let store = SqliteStore::open(&path).await.expect("opens again");
    let passage = store.passage(&first_passage()).await.expect("reads");
    assert_eq!(passage.expect("still there").text, "Invented: kept.");

    let mut connection = raw(&path).await;
    let data: Vec<u8> = sqlx::query_scalar("SELECT data FROM passage_vector")
        .fetch_one(&mut connection)
        .await
        .expect("reads");
    assert_eq!(data, [0x00, 0x00, 0xc0, 0x3f, 0x00, 0x00, 0x00, 0xc0]);
}

#[tokio::test]
async fn removal_leaves_no_row_of_the_manual() {
    let (store, _folder, path) = new_store().await;
    let manual = manual("Invented: removed.");
    store
        .replace_manual(&settings(), &manual)
        .await
        .expect("writes");
    let tables = ["manual", "manual_motorcycle", "passage", "passage_vector"];
    let mut connection = raw(&path).await;
    for table in tables {
        assert_eq!(rows(&mut connection, table).await, 1, "{table}");
    }

    assert!(store.remove_manual(&manual.id).await.expect("removes"));
    for table in tables {
        assert_eq!(rows(&mut connection, table).await, 0, "{table}");
    }
}

#[tokio::test]
async fn a_database_failure_halfway_leaves_the_earlier_data() {
    let (store, _folder, path) = new_store().await;
    store
        .replace_manual(&settings(), &manual("Invented: earlier."))
        .await
        .expect("writes");
    let mut connection = raw(&path).await;
    // The vector is the last row written, after the old data is gone and the new passage is in.
    sqlx::query(
        "CREATE TRIGGER fail BEFORE INSERT ON passage_vector
         BEGIN SELECT RAISE(ABORT, 'invented failure'); END",
    )
    .execute(&mut connection)
    .await
    .expect("creates the trigger");

    let failed = store
        .replace_manual(&settings(), &manual("Invented: later."))
        .await;
    assert!(matches!(failed, Err(StoreError::Backend(_))), "{failed:?}");

    let passage = store.passage(&first_passage()).await.expect("reads");
    assert_eq!(passage.expect("still there").text, "Invented: earlier.");
    assert_eq!(rows(&mut connection, "passage_vector").await, 1);
}

#[tokio::test]
async fn a_query_on_a_locked_database_times_out() {
    let (store, _folder, path) = new_store().await;
    store
        .replace_manual(&settings(), &manual("Invented: earlier."))
        .await
        .expect("writes");
    store.close().await;
    let store = SqliteStore::open_with_timeout(&path, Duration::from_millis(200))
        .await
        .expect("opens");
    let mut other = raw(&path).await;
    sqlx::query("BEGIN EXCLUSIVE")
        .execute(&mut other)
        .await
        .expect("locks");

    let started = Instant::now();
    let write = store
        .replace_manual(&settings(), &manual("Invented: later."))
        .await;
    assert!(matches!(write, Err(StoreError::Timeout)), "{write:?}");
    let search = store
        .search(&settings(), &[1.0, 0.0], &Scope::General, 1)
        .await;
    assert!(matches!(search, Err(StoreError::Timeout)), "{search:?}");
    let read = store.passage(&first_passage()).await;
    assert!(matches!(read, Err(StoreError::Timeout)), "{read:?}");
    let removal = store.remove_manual(&manual("").id).await;
    assert!(matches!(removal, Err(StoreError::Timeout)), "{removal:?}");
    assert!(started.elapsed() < Duration::from_secs(5));

    sqlx::query("ROLLBACK")
        .execute(&mut other)
        .await
        .expect("unlocks");
    let passage = store.passage(&first_passage()).await.expect("reads");
    assert_eq!(passage.expect("still there").text, "Invented: earlier.");
}
