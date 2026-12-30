//! What only the SQLite adapter must do. All text here is invented.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ecta_core::{
    IndexSettings, Manual, ManualId, NewPassage, PassageId, PassageStore, Scope, StoreError,
    VectorSearch,
};
use ecta_resilience::Policy;
use ecta_storage_sqlite::{SqliteLimits, SqliteStore};
use sqlx::{Connection, Row, SqliteConnection, sqlite::SqliteConnectOptions};
use tokio::time::sleep;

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

/// Short limits, so that the tests of a locked database do not take long.
fn quick() -> SqliteLimits {
    let limits = SqliteLimits::default();
    SqliteLimits {
        policy: Policy {
            first_wait: Duration::from_millis(10),
            breaker_open: Duration::from_millis(500),
            ..limits.policy
        },
        busy_wait: Duration::from_millis(100),
        ..limits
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
    let store = SqliteStore::open_with(&path, quick()).await.expect("opens");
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
    // Four operations, three attempts each, every one waiting for the lock.
    let elapsed = started.elapsed();
    assert!(elapsed >= Duration::from_millis(1200), "{elapsed:?}");
    // Each has its own limit of 10 s; this leaves room for a loaded machine.
    assert!(elapsed < Duration::from_secs(45), "{elapsed:?}");

    sqlx::query("ROLLBACK")
        .execute(&mut other)
        .await
        .expect("unlocks");
    let passage = store.passage(&first_passage()).await.expect("reads");
    assert_eq!(passage.expect("still there").text, "Invented: earlier.");
}

#[tokio::test]
async fn opening_an_up_to_date_database_needs_no_write_lock() {
    let (store, _folder, path) = new_store().await;
    store.close().await;
    let mut other = raw(&path).await;
    sqlx::query("BEGIN IMMEDIATE")
        .execute(&mut other)
        .await
        .expect("takes the write lock");

    let opened = SqliteStore::open_with(&path, quick()).await;
    assert!(opened.is_ok(), "{opened:?}");
}

#[tokio::test]
async fn first_opens_of_a_new_file_at_the_same_time_all_succeed() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    // A race does not happen every time, so it gets many chances.
    for round in 0..30 {
        let path = folder.path().join(format!("{round}.db"));
        let (one, two, three) = tokio::join!(
            SqliteStore::open(&path),
            SqliteStore::open(&path),
            SqliteStore::open(&path),
        );
        for opened in [one, two, three] {
            let store = opened.unwrap_or_else(|error| panic!("round {round}: {error:?}"));
            store.close().await;
        }
    }
}

#[tokio::test]
async fn of_two_writers_at_once_with_different_settings_one_is_refused() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let other = IndexSettings {
        embedding_model: "another-model".to_owned(),
        ..settings()
    };
    for round in 0..20 {
        let path = folder.path().join(format!("{round}.db"));
        // Long waits: only the settings may refuse a writer, however slow the disk is.
        let mut patient = SqliteLimits::default();
        patient.policy.total_timeout = Duration::from_secs(60);
        patient.busy_wait = Duration::from_secs(10);
        let first = SqliteStore::open_with(&path, patient.clone())
            .await
            .expect("opens");
        let second = SqliteStore::open_with(&path, patient).await.expect("opens");
        let mut theirs = manual("Invented: theirs.");
        theirs.id = ManualId::new("b".repeat(64)).expect("a valid ID");

        let (mine, ours) = (settings(), manual("Invented: mine."));
        let (one, two) = tokio::join!(
            first.replace_manual(&mine, &ours),
            second.replace_manual(&other, &theirs),
        );
        let (winner, refused) = match (one, two) {
            (Ok(()), Err(error)) => (&mine, error),
            (Err(error), Ok(())) => (&other, error),
            results => panic!("round {round}: {results:?}"),
        };
        assert!(
            matches!(refused, StoreError::SettingsMismatch { .. }),
            "round {round}: {refused:?}"
        );
        let mut connection = raw(&path).await;
        assert_eq!(rows(&mut connection, "manual").await, 1);
        assert_eq!(rows(&mut connection, "passage_vector").await, 1);
        let found = first.search(winner, &[1.0, 0.0], &Scope::General, 9).await;
        assert_eq!(found.expect("the winner's settings").len(), 1);
    }
}

#[tokio::test]
async fn a_commit_that_cannot_get_the_lock_writes_nothing() {
    let (store, _folder, path) = new_store().await;
    store.close().await;
    let store = SqliteStore::open_with(&path, quick()).await.expect("opens");
    store
        .replace_manual(&settings(), &manual("Invented: earlier."))
        .await
        .expect("writes");
    // A reader in a transaction lets a writer start, but not commit.
    let mut other = raw(&path).await;
    sqlx::query("BEGIN")
        .execute(&mut other)
        .await
        .expect("begins");
    assert_eq!(rows(&mut other, "manual").await, 1);

    let write = store
        .replace_manual(&settings(), &manual("Invented: later."))
        .await;
    assert!(matches!(write, Err(StoreError::Timeout)), "{write:?}");
    sqlx::query("ROLLBACK")
        .execute(&mut other)
        .await
        .expect("unlocks");

    let passage = store.passage(&first_passage()).await.expect("reads");
    assert_eq!(passage.expect("still there").text, "Invented: earlier.");
    store
        .replace_manual(&settings(), &manual("Invented: later."))
        .await
        .expect("the connection is usable again");
}

#[tokio::test]
async fn a_stored_vector_without_a_cosine_is_refused() {
    let (store, _folder, path) = new_store().await;
    store
        .replace_manual(&settings(), &manual("Invented: damaged."))
        .await
        .expect("writes");
    let mut connection = raw(&path).await;
    for damaged in [[0.0, 0.0], [f32::NAN, 1.0], [1.0, f32::INFINITY]] {
        let data: Vec<u8> = damaged.iter().flat_map(|v: &f32| v.to_le_bytes()).collect();
        sqlx::query("UPDATE passage_vector SET data = ?")
            .bind(data)
            .execute(&mut connection)
            .await
            .expect("damages the vector");
        let found = store
            .search(&settings(), &[1.0, 0.0], &Scope::General, 1)
            .await;
        assert!(
            matches!(found, Err(StoreError::Backend(_))),
            "{damaged:?}: {found:?}"
        );
    }
}

#[test]
fn the_default_limits_are_those_of_the_design() {
    let expected = SqliteLimits {
        policy: Policy {
            total_timeout: Duration::from_secs(10),
            max_attempts: 3,
            first_wait: Duration::from_millis(100),
            breaker_threshold: 5,
            breaker_open: Duration::from_secs(30),
        },
        connections: 4,
        busy_wait: Duration::from_secs(1),
        open_timeout: Duration::from_secs(60),
    };
    assert_eq!(SqliteLimits::default(), expected);
}

/// Holds a lock far longer than one attempt waits.
async fn hold(connection: &mut SqliteConnection) {
    sleep(Duration::from_millis(600)).await;
    sqlx::query("ROLLBACK")
        .execute(connection)
        .await
        .expect("unlocks");
}

#[tokio::test]
async fn a_write_that_finds_the_database_busy_is_run_again() {
    let (store, _folder, path) = new_store().await;
    store.close().await;
    // Attempts enough for a minute, so that a slow machine cannot use them up.
    let mut patient = quick();
    patient.policy.max_attempts = 30;
    patient.policy.total_timeout = Duration::from_secs(60);
    patient.busy_wait = Duration::from_millis(10);
    let store = SqliteStore::open_with(&path, patient).await.expect("opens");
    let mut other = raw(&path).await;

    // Busy from the start: the lock of another writer.
    sqlx::query("BEGIN IMMEDIATE")
        .execute(&mut other)
        .await
        .expect("locks");
    let earlier = manual("Invented: earlier.");
    let settings = settings();
    let (written, ()) = tokio::join!(store.replace_manual(&settings, &earlier), hold(&mut other));
    written.expect("a later attempt writes");

    // Busy only at the commit: a reader in a transaction.
    sqlx::query("BEGIN")
        .execute(&mut other)
        .await
        .expect("begins");
    assert_eq!(rows(&mut other, "manual").await, 1);
    let later = manual("Invented: later.");
    let (written, ()) = tokio::join!(store.replace_manual(&settings, &later), hold(&mut other));
    written.expect("a later attempt commits");
    let passage = store.passage(&first_passage()).await.expect("reads");
    assert_eq!(passage.expect("there").text, "Invented: later.");
}

#[tokio::test]
async fn five_failures_open_the_breaker_until_a_trial_succeeds() {
    let (store, _folder, path) = new_store().await;
    store.close().await;
    // Open long enough that a loaded machine asks while it still is.
    let mut limits = quick();
    limits.policy.breaker_open = Duration::from_secs(2);
    let store = SqliteStore::open_with(&path, limits).await.expect("opens");
    let mut other = raw(&path).await;
    sqlx::query("BEGIN EXCLUSIVE")
        .execute(&mut other)
        .await
        .expect("locks");
    for _ in 0..5 {
        let read = store.passage(&first_passage()).await;
        assert!(matches!(read, Err(StoreError::Timeout)), "{read:?}");
    }
    sqlx::query("ROLLBACK")
        .execute(&mut other)
        .await
        .expect("unlocks");

    // The database is free again, but it is not asked yet, by this handle or a copy of it.
    let read = store.clone().passage(&first_passage()).await;
    assert!(matches!(read, Err(StoreError::Unavailable)), "{read:?}");
    let write = store
        .replace_manual(&settings(), &manual("Invented: refused."))
        .await;
    assert!(matches!(write, Err(StoreError::Unavailable)), "{write:?}");

    sleep(Duration::from_millis(2100)).await;
    assert_eq!(store.passage(&first_passage()).await.expect("reads"), None);
}

#[tokio::test]
async fn refusals_do_not_open_the_breaker() {
    let (store, _folder, _path) = new_store().await;
    store
        .replace_manual(&settings(), &manual("Invented: kept."))
        .await
        .expect("writes");
    let other = IndexSettings {
        embedding_model: "another-model".to_owned(),
        ..settings()
    };
    for _ in 0..6 {
        let refused = store
            .replace_manual(&other, &manual("Invented: refused."))
            .await;
        assert!(matches!(refused, Err(StoreError::SettingsMismatch { .. })));
    }
    assert!(
        store
            .passage(&first_passage())
            .await
            .expect("reads")
            .is_some()
    );
}

#[tokio::test]
async fn a_damaged_file_opens_the_breaker() {
    let (store, _folder, path) = new_store().await;
    store.close().await;
    // One connection: what another one still remembers of the file would change its answer.
    let one = SqliteLimits {
        connections: 1,
        ..quick()
    };
    let store = SqliteStore::open_with(&path, one).await.expect("opens");
    let damage = vec![b'x'; std::fs::read(&path).expect("reads").len()];
    std::fs::write(&path, damage).expect("damages the file");
    for _ in 0..5 {
        let read = store.passage(&first_passage()).await;
        assert!(matches!(read, Err(StoreError::Backend(_))), "{read:?}");
    }
    let read = store.passage(&first_passage()).await;
    assert!(matches!(read, Err(StoreError::Unavailable)), "{read:?}");
}

#[tokio::test]
async fn opening_waits_for_another_opening_as_long_as_its_own_limit() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let path = folder.path().join("ecta.db");
    let options = SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true);
    let mut other = SqliteConnection::connect_with(&options)
        .await
        .expect("creates the file");
    // As a first opening that is writing: nothing can even read.
    sqlx::query("BEGIN EXCLUSIVE")
        .execute(&mut other)
        .await
        .expect("locks");

    // Its own limit still ends it.
    let short = SqliteLimits {
        open_timeout: Duration::from_millis(300),
        ..quick()
    };
    let refused = SqliteStore::open_with(&path, short).await;
    assert!(matches!(refused, Err(StoreError::Timeout)), "{refused:?}");

    // Far longer than three attempts with the busy wait of a query.
    let release = async {
        sleep(Duration::from_millis(1500)).await;
        sqlx::query("ROLLBACK")
            .execute(&mut other)
            .await
            .expect("unlocks");
    };
    // A query limit as long as the opening one, so that it cannot hide a long wait of a query.
    let mut patient = quick();
    patient.policy.total_timeout = Duration::from_secs(60);
    let (opened, ()) = tokio::join!(SqliteStore::open_with(&path, patient), release);
    let store = opened.expect("opens once the lock is gone");

    // Queries keep their own, short, wait.
    sqlx::query("BEGIN EXCLUSIVE")
        .execute(&mut other)
        .await
        .expect("locks again");
    let started = Instant::now();
    let read = store.passage(&first_passage()).await;
    assert!(matches!(read, Err(StoreError::Timeout)), "{read:?}");
    assert!(started.elapsed() < Duration::from_secs(30));
}

#[tokio::test]
async fn removed_text_does_not_stay_in_the_file() {
    let (store, _folder, path) = new_store().await;
    let text = "Invented: the word zebrawood marks this passage.";
    store
        .replace_manual(&settings(), &manual(text))
        .await
        .expect("writes");
    let holds = || {
        let bytes = std::fs::read(&path).expect("reads the file");
        bytes.windows(9).any(|window| window == b"zebrawood")
    };
    assert!(holds());

    assert!(store.remove_manual(&manual("").id).await.expect("removes"));
    store.close().await;
    assert!(!holds());
}

/// One attempt that waits as long as it takes: no retry can hide a transaction that does not
/// wait for the write lock.
fn single_attempt() -> SqliteLimits {
    let mut limits = quick();
    limits.policy.max_attempts = 1;
    limits.policy.total_timeout = Duration::from_secs(60);
    limits.busy_wait = Duration::from_secs(30);
    limits
}

#[tokio::test]
async fn a_write_waits_for_the_write_lock_from_the_start() {
    let (store, _folder, path) = new_store().await;
    store.close().await;
    let store = SqliteStore::open_with(&path, single_attempt())
        .await
        .expect("opens");
    let mut other = raw(&path).await;
    sqlx::query("BEGIN IMMEDIATE")
        .execute(&mut other)
        .await
        .expect("takes the write lock");

    // A transaction that read first and asked for the lock later would be refused at once.
    let manual = manual("Invented: waited.");
    let settings = settings();
    let (written, ()) = tokio::join!(store.replace_manual(&settings, &manual), hold(&mut other));
    written.expect("the one attempt waits and writes");
}

#[tokio::test]
async fn a_first_opening_waits_for_the_write_lock_from_the_start() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let path = folder.path().join("ecta.db");
    let options = SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true);
    let mut other = SqliteConnection::connect_with(&options)
        .await
        .expect("creates the file");
    // As a database with a migration still to apply: the opening reads its record first, and a
    // transaction that has read is refused the write lock at once. (On a file without the
    // table, the first statement already writes, and would wait either way.)
    sqlx::query(
        "CREATE TABLE _sqlx_migrations (version BIGINT PRIMARY KEY, description TEXT NOT NULL,
         installed_on TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP, success BOOLEAN NOT NULL,
         checksum BLOB NOT NULL, execution_time BIGINT NOT NULL)",
    )
    .execute(&mut other)
    .await
    .expect("creates sqlx's table");
    sqlx::query("BEGIN IMMEDIATE")
        .execute(&mut other)
        .await
        .expect("takes the write lock");

    let (opened, ()) = tokio::join!(
        SqliteStore::open_with(&path, single_attempt()),
        hold(&mut other)
    );
    opened.expect("the one attempt waits and migrates");
}
