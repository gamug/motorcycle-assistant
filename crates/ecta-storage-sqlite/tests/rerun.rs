//! The constitution's rerun rule. In its own file, so changing the working folder of this test
//! process disturbs no other test. All text here is invented.

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use ecta_core::{IndexSettings, Manual, ManualId, NewPassage, PassageStore};
use ecta_storage_sqlite::SqliteStore;
use sqlx::{AssertSqlSafe, Connection, SqliteConnection, sqlite::SqliteConnectOptions};

fn manual(digit: &str) -> Manual {
    Manual {
        id: ManualId::new(digit.repeat(64)).expect("a valid ID"),
        file: format!("invented-{digit}.pdf"),
        general: false,
        motorcycles: BTreeSet::from(["entry-two".to_owned(), "entry-one".to_owned()]),
        passages: (0..40)
            .map(|chunk| NewPassage {
                page: 1,
                chunk,
                text: format!("Invented line {chunk}."),
                ocr: false,
                vector: vec![1.0, chunk as f32],
            })
            .collect(),
    }
}

/// Every table with its definition, and every row of it, as text. Left out are the two columns
/// of the exception to the rerun rule that `.sdd/PLAN.md` records.
async fn contents(path: &Path) -> Vec<String> {
    let mut connection = connect(path).await;
    let tables: Vec<(String, String)> =
        sqlx::query_as("SELECT name, coalesce(sql, '') FROM sqlite_schema ORDER BY name")
            .fetch_all(&mut connection)
            .await
            .expect("lists the schema");
    let mut lines = Vec::new();
    for (table, definition) in tables {
        lines.push(format!("{table}: {definition}"));
        let columns: Vec<String> = sqlx::query_scalar(
            "SELECT name FROM pragma_table_info(?)
             WHERE NOT (? = '_sqlx_migrations' AND name IN ('installed_on', 'execution_time'))",
        )
        .bind(&table)
        .bind(&table)
        .fetch_all(&mut connection)
        .await
        .expect("lists the columns");
        // An index has no columns of its own to read.
        if columns.is_empty() {
            continue;
        }
        let row: Vec<String> = columns
            .iter()
            .map(|column| format!("quote(\"{column}\")"))
            .collect();
        let sql = format!(
            "SELECT {} FROM \"{table}\" ORDER BY 1",
            row.join(" || ',' || ")
        );
        let rows: Vec<String> = sqlx::query_scalar(AssertSqlSafe(sql))
            .fetch_all(&mut connection)
            .await
            .expect("reads the rows");
        lines.extend(rows.into_iter().map(|row| format!("{table}({row})")));
    }
    lines
}

/// Makes a database in the current folder, by a relative path, and returns what it holds.
async fn build(folder: &Path) -> Vec<String> {
    env::set_current_dir(folder).expect("changes the working folder");
    let settings = IndexSettings {
        embedding_model: "invented-model".to_owned(),
        dimensions: 2,
        quantization: "float32".to_owned(),
    };
    let store = SqliteStore::open(Path::new("ecta.db"))
        .await
        .expect("opens");
    for digit in ["a", "b"] {
        store
            .replace_manual(&settings, &manual(digit))
            .await
            .expect("writes");
    }
    store.close().await;
    let bytes = fs::read("ecta.db").expect("reads the database");
    // Opening an up-to-date database changes nothing.
    let store = SqliteStore::open(Path::new("ecta.db"))
        .await
        .expect("opens");
    store.close().await;
    assert_eq!(fs::read("ecta.db").expect("reads the database"), bytes);
    contents(Path::new("ecta.db")).await
}

#[tokio::test]
async fn the_same_writes_give_the_same_database_in_another_folder() {
    let home = env::current_dir().expect("a working folder");
    let first = tempfile::tempdir().expect("a temporary folder");
    let second = tempfile::tempdir().expect("a temporary folder");

    let one = build(first.path()).await;
    // Long enough for a stored time of day, in whole seconds, to differ.
    std::thread::sleep(Duration::from_millis(1100));
    let two = build(second.path()).await;
    env::set_current_dir(home).expect("restores the working folder");

    // Both manuals, their motorcycles, passages and vectors, and the settings were compared.
    assert!(one.len() > 160, "{} lines", one.len());
    assert_eq!(one, two);
}

/// Git on this computer, without the settings a hook passes on to what it starts.
fn git(folder: &Path, args: &[&str]) {
    let mut command = Command::new("git");
    command.current_dir(folder).args(args);
    for (name, _) in env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    let status = command.status().expect("git runs");
    assert!(status.success(), "git {args:?}");
}

/// The migrations are built into the program byte for byte, and their checksum is stored in each
/// database. A checkout that turns LF into CRLF would change both.
#[test]
fn migrations_check_out_with_lf_whatever_the_line_ending_setting() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let migrations = Path::new("crates/ecta-storage-sqlite/migrations");
    let repository = tempfile::tempdir().expect("a temporary folder");
    let copy = repository.path().join(migrations);
    fs::create_dir_all(&copy).expect("creates folders");
    fs::copy(
        root.join(".gitattributes"),
        repository.path().join(".gitattributes"),
    )
    .expect("copies the attributes");
    let names: Vec<_> = fs::read_dir(root.join(migrations))
        .expect("lists the migrations")
        .map(|entry| entry.expect("an entry").file_name())
        .collect();
    assert!(!names.is_empty());
    for name in &names {
        let original = fs::read(root.join(migrations).join(name)).expect("reads");
        assert!(!original.contains(&b'\r'), "{name:?} has CRLF line endings");
        fs::write(copy.join(name), original).expect("copies");
    }

    git(repository.path(), &["init", "--quiet"]);
    git(repository.path(), &["-c", "core.autocrlf=true", "add", "."]);
    for name in &names {
        fs::remove_file(copy.join(name)).expect("removes");
    }
    git(
        repository.path(),
        &[
            "-c",
            "core.autocrlf=true",
            "checkout-index",
            "--all",
            "--force",
        ],
    );
    for name in &names {
        let checked_out = fs::read(copy.join(name)).expect("reads");
        assert!(!checked_out.contains(&b'\r'), "{name:?} came out with CRLF");
    }
}

async fn connect(path: &Path) -> SqliteConnection {
    let options = SqliteConnectOptions::new().filename(path);
    SqliteConnection::connect_with(&options)
        .await
        .expect("the database opens")
}

/// The record of when a migration ran and how long it took is sqlx's: it is left as written.
#[tokio::test]
async fn opening_leaves_the_record_of_the_migrations_as_it_is() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let path = folder.path().join("ecta.db");
    SqliteStore::open(&path).await.expect("opens").close().await;
    let mut connection = connect(&path).await;
    sqlx::query(
        "UPDATE _sqlx_migrations SET installed_on = '2001-02-03 04:05:06', execution_time = 7",
    )
    .execute(&mut connection)
    .await
    .expect("changes the record");

    SqliteStore::open(&path).await.expect("opens").close().await;
    let record: (String, i64) =
        sqlx::query_as("SELECT CAST(installed_on AS TEXT), execution_time FROM _sqlx_migrations")
            .fetch_one(&mut connection)
            .await
            .expect("reads the record");
    assert_eq!(record, ("2001-02-03 04:05:06".to_owned(), 7));
}
