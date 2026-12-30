//! The SQLite adapter of the storage interfaces (`adr-005`), with the schema of `adr-015`.
//!
//! Every write is one transaction. Each operation runs through `ecta-resilience` with the limits
//! of [`SqliteLimits`]: while the database is busy it is run again from the start, and after
//! repeated failures it is refused for a while. The time limit does not cut off the commit of a
//! write, so that an error never stands for a write that happened; the busy wait bounds the
//! commit's wait for a lock. A query given up at the limit stops at its next row; one that has no
//! row to give yet goes on to its end, and its connection stays busy until then. The same writes
//! to a new database give the same rows in every table; only the two columns where `sqlx` notes
//! when each migration ran and how long it took differ.
//!
//! Failures are logged (`adr-016`) as the name of the operation and a stable code, never an
//! error's own text, which can hold what was stored. `sqlx` logs no statements.

use std::error::Error;
use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use ecta_core::{
    IndexSettings, Manual, ManualId, Match, Passage, PassageId, PassageStore, Scope, StoreError,
    VectorSearch, rank,
};
use ecta_resilience::{Error as CallError, Failure, Policy, Resilient, Verdict, log_refusal};
use sqlx::migrate::{MigrateError, Migrator};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions, SqliteRow};
use sqlx::{ConnectOptions, Row, Sqlite, SqliteConnection, Transaction};

static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// A stored vector that cannot take part in a search.
#[derive(Debug)]
struct DamagedVector;

impl fmt::Display for DamagedVector {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a stored vector cannot be used")
    }
}

impl Error for DamagedVector {}

/// The limits of the adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqliteLimits {
    /// The time limit, retries and breaker of every operation.
    pub policy: Policy,
    pub connections: u32,
    /// How long one attempt waits for a lock that another connection holds. SQLite's waits run
    /// longer than this nominal time. The commit of a write is outside the time limit, so a write
    /// on a locked database can exceed that limit by the wait for the lock.
    pub busy_wait: Duration,
    /// The time limit of opening and migrating, in place of the policy's, and how long it waits
    /// for a lock. Its commit is outside the limit too, so opening can exceed it in the same way.
    pub open_timeout: Duration,
}

impl Default for SqliteLimits {
    fn default() -> Self {
        Self {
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
        }
    }
}

/// Manuals, passages and vectors in one SQLite file. Its copies share one breaker.
#[derive(Debug, Clone)]
pub struct SqliteStore {
    pool: SqlitePool,
    calls: Arc<Resilient>,
}

impl SqliteStore {
    /// Opens the database, creating it if there is none, and applies the missing migrations.
    pub async fn open(path: &Path) -> Result<Self, StoreError> {
        Self::open_with(path, SqliteLimits::default()).await
    }

    /// Like [`SqliteStore::open`], with other limits.
    pub async fn open_with(path: &Path, limits: SqliteLimits) -> Result<Self, StoreError> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .foreign_keys(true)
            // While another connection holds a lock, SQLite retries with growing pauses.
            .busy_timeout(limits.busy_wait)
            // Removed text and vectors are overwritten, so they do not stay in the file.
            .pragma("secure_delete", "ON")
            // Statements hold nothing the log needs, and `sqlx` would log them by itself.
            .disable_statement_logging();
        let pool_options = SqlitePoolOptions::new()
            .max_connections(limits.connections)
            .acquire_timeout(limits.policy.total_timeout);
        // Opening waits for a lock as long as its own limit allows, since another process may be
        // migrating. It has its own connection for that, so queries keep their short wait.
        let waiting = options.clone().busy_timeout(limits.open_timeout);
        let waiting_options = SqlitePoolOptions::new()
            .max_connections(1)
            .acquire_timeout(limits.open_timeout);
        let opening = Resilient::new(Policy {
            total_timeout: limits.open_timeout,
            ..limits.policy.clone()
        });
        let pool = opening
            .run_then(
                "storage.open",
                classify,
                || async {
                    let migrator = waiting_options
                        .clone()
                        .connect_with(waiting.clone())
                        .await
                        .map_err(failure)?;
                    let transaction = migrate(&migrator).await?;
                    Ok((migrator, transaction))
                },
                |(migrator, transaction)| {
                    let (pool_options, options) = (pool_options.clone(), options.clone());
                    async move {
                        if let Some(transaction) = transaction {
                            transaction.commit().await.map_err(failure)?;
                        }
                        migrator.close().await;
                        pool_options.connect_with(options).await.map_err(failure)
                    }
                },
            )
            .await
            .map_err(outcome)?;
        Ok(Self {
            pool,
            calls: Arc::new(Resilient::new(limits.policy)),
        })
    }

    /// Waits for the operations in progress and closes the database.
    pub async fn close(&self) {
        self.pool.close().await;
    }
}

/// Applies the missing migrations. When that means writing, it returns the transaction to commit.
/// A database that is up to date is only read, so it opens while another writes.
async fn migrate(pool: &SqlitePool) -> Result<Option<Transaction<'static, Sqlite>>, StoreError> {
    if !needs_migration(pool).await? {
        // Still checks that the database and the program agree on the migrations.
        MIGRATOR.run(pool).await.map_err(migration_failure)?;
        return Ok(None);
    }
    // Under the write lock from the start, so that of two first openings the second waits and
    // then finds the work done.
    let mut transaction = writer(pool).await?;
    MIGRATOR
        .run(&mut *transaction)
        .await
        .map_err(migration_failure)?;
    Ok(Some(transaction))
}

/// Whether a migration is missing.
async fn needs_migration(pool: &SqlitePool) -> Result<bool, StoreError> {
    let table: i64 =
        sqlx::query_scalar("SELECT count(*) FROM sqlite_schema WHERE name = '_sqlx_migrations'")
            .fetch_one(pool)
            .await
            .map_err(failure)?;
    if table == 0 {
        return Ok(true);
    }
    let applied: Vec<i64> = sqlx::query_scalar("SELECT version FROM _sqlx_migrations")
        .fetch_all(pool)
        .await
        .map_err(failure)?;
    Ok(MIGRATOR
        .iter()
        .any(|migration| !applied.contains(&migration.version)))
}

/// A transaction that takes the write lock at once, so it cannot fail halfway for want of it.
async fn writer(pool: &SqlitePool) -> Result<Transaction<'static, Sqlite>, StoreError> {
    pool.begin_with("BEGIN IMMEDIATE").await.map_err(failure)
}

impl PassageStore for SqliteStore {
    async fn replace_manual(
        &self,
        settings: &IndexSettings,
        manual: &Manual,
    ) -> Result<(), StoreError> {
        settings
            .check_manual(manual)
            .inspect_err(|_| log_refusal("storage.replace_manual", "storage.invalid_input"))?;
        // Writing the same manual again changes nothing, so the whole transaction may run again.
        self.calls
            .run_then(
                "storage.replace_manual",
                classify,
                || async {
                    let mut transaction = writer(&self.pool).await?;
                    record(&mut transaction, settings).await?;
                    write(&mut transaction, manual).await?;
                    Ok(transaction)
                },
                |transaction| async { transaction.commit().await.map_err(failure) },
            )
            .await
            .map_err(outcome)
    }

    async fn remove_manual(&self, id: &ManualId) -> Result<bool, StoreError> {
        self.calls
            .run_then(
                "storage.remove_manual",
                classify,
                || async {
                    let mut transaction = writer(&self.pool).await?;
                    let removed = delete(&mut transaction, id).await?;
                    Ok((transaction, removed))
                },
                |(transaction, removed)| async move {
                    transaction.commit().await.map_err(failure)?;
                    Ok(removed)
                },
            )
            .await
            .map_err(outcome)
    }

    async fn passage(&self, id: &PassageId) -> Result<Option<Passage>, StoreError> {
        self.calls
            .run("storage.passage", classify, || async {
                let row = sqlx::query(
                    "SELECT text, ocr FROM passage
                     WHERE manual_id = ? AND page = ? AND chunk = ?",
                )
                .bind(id.manual.as_str())
                .bind(id.page)
                .bind(id.chunk)
                .fetch_optional(&self.pool)
                .await
                .map_err(failure)?;
                row.map(|row| {
                    Ok(Passage {
                        id: id.clone(),
                        text: row.try_get("text").map_err(failure)?,
                        ocr: row.try_get("ocr").map_err(failure)?,
                    })
                })
                .transpose()
            })
            .await
            .map_err(outcome)
    }
}

impl VectorSearch for SqliteStore {
    async fn search(
        &self,
        settings: &IndexSettings,
        vector: &[f32],
        scope: &Scope,
        limit: usize,
    ) -> Result<Vec<Match>, StoreError> {
        settings
            .check_vector(vector)
            .inspect_err(|_| log_refusal("storage.search", "storage.invalid_input"))?;
        let entry = match scope {
            Scope::General => None,
            Scope::CatalogEntry(entry) => Some(entry.as_str()),
        };
        let candidates = self
            .calls
            .run("storage.search", classify, || async {
                // One transaction, so the settings and the vectors are of the same moment.
                let mut transaction = self.pool.begin().await.map_err(failure)?;
                if let Some(stored) = stored_settings(&mut transaction).await? {
                    settings.check_stored(&stored)?;
                }
                let rows = sqlx::query(
                    "SELECT v.manual_id, v.page, v.chunk, v.data
                     FROM passage_vector AS v JOIN manual AS m ON m.id = v.manual_id
                     WHERE m.general = 1 OR EXISTS (
                         SELECT 1 FROM manual_motorcycle AS mm
                         WHERE mm.manual_id = m.id AND mm.catalog_entry_id = ?)",
                )
                .bind(entry)
                .fetch_all(&mut *transaction)
                .await
                .map_err(failure)?;
                rows.iter()
                    .map(|row| candidate(row, settings))
                    .collect::<Result<Vec<_>, _>>()
            })
            .await
            .map_err(outcome)?;
        Ok(rank(vector, candidates, limit))
    }
}

async fn stored_settings(
    connection: &mut SqliteConnection,
) -> Result<Option<IndexSettings>, StoreError> {
    let row = sqlx::query(
        "SELECT embedding_model, dimensions, quantization FROM index_settings WHERE id = 1",
    )
    .fetch_optional(connection)
    .await
    .map_err(failure)?;
    row.map(|row| {
        Ok(IndexSettings {
            embedding_model: row.try_get("embedding_model").map_err(failure)?,
            dimensions: row.try_get("dimensions").map_err(failure)?,
            quantization: row.try_get("quantization").map_err(failure)?,
        })
    })
    .transpose()
}

/// Records the settings of the first write and refuses other ones afterwards.
async fn record(
    connection: &mut SqliteConnection,
    settings: &IndexSettings,
) -> Result<(), StoreError> {
    if let Some(stored) = stored_settings(connection).await? {
        return settings.check_stored(&stored);
    }
    sqlx::query(
        "INSERT INTO index_settings (id, embedding_model, dimensions, quantization)
         VALUES (1, ?, ?, ?)",
    )
    .bind(&settings.embedding_model)
    .bind(settings.dimensions)
    .bind(&settings.quantization)
    .execute(connection)
    .await
    .map_err(failure)?;
    Ok(())
}

/// Removes a manual; the schema removes what belongs to it.
async fn delete(connection: &mut SqliteConnection, id: &ManualId) -> Result<bool, StoreError> {
    let deleted = sqlx::query("DELETE FROM manual WHERE id = ?")
        .bind(id.as_str())
        .execute(connection)
        .await
        .map_err(failure)?;
    Ok(deleted.rows_affected() > 0)
}

async fn write(connection: &mut SqliteConnection, manual: &Manual) -> Result<(), StoreError> {
    let id = manual.id.as_str();
    delete(connection, &manual.id).await?;
    sqlx::query("INSERT INTO manual (id, file, general) VALUES (?, ?, ?)")
        .bind(id)
        .bind(&manual.file)
        .bind(manual.general)
        .execute(&mut *connection)
        .await
        .map_err(failure)?;
    for entry in &manual.motorcycles {
        sqlx::query("INSERT INTO manual_motorcycle (manual_id, catalog_entry_id) VALUES (?, ?)")
            .bind(id)
            .bind(entry)
            .execute(&mut *connection)
            .await
            .map_err(failure)?;
    }
    for passage in &manual.passages {
        sqlx::query(
            "INSERT INTO passage (manual_id, page, chunk, text, ocr) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(passage.page)
        .bind(passage.chunk)
        .bind(&passage.text)
        .bind(passage.ocr)
        .execute(&mut *connection)
        .await
        .map_err(passage_failure)?;
        let data: Vec<u8> = passage
            .vector
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        sqlx::query(
            "INSERT INTO passage_vector (manual_id, page, chunk, data) VALUES (?, ?, ?, ?)",
        )
        .bind(id)
        .bind(passage.page)
        .bind(passage.chunk)
        .bind(data)
        .execute(&mut *connection)
        .await
        .map_err(failure)?;
    }
    Ok(())
}

fn candidate(
    row: &SqliteRow,
    settings: &IndexSettings,
) -> Result<(PassageId, Vec<f32>), StoreError> {
    let id = PassageId {
        manual: ManualId::new(row.try_get::<String, _>("manual_id").map_err(failure)?)?,
        page: row.try_get("page").map_err(failure)?,
        chunk: row.try_get("chunk").map_err(failure)?,
    };
    let data: Vec<u8> = row.try_get("data").map_err(failure)?;
    let (values, rest) = data.as_chunks::<4>();
    let vector: Vec<f32> = values
        .iter()
        .map(|bytes| f32::from_le_bytes(*bytes))
        .collect();
    // A damaged row would otherwise score as no number and take a place in the answer.
    if !rest.is_empty() || settings.check_vector(&vector).is_err() {
        return Err(StoreError::Backend(Box::new(DamagedVector)));
    }
    Ok((id, vector))
}

fn failure(error: sqlx::Error) -> StoreError {
    StoreError::Backend(Box::new(error) as Box<dyn Error + Send + Sync>)
}

/// What an error says about the database, for the retries, the breaker and the log.
fn classify(error: &StoreError) -> Verdict {
    let refused = |code| Verdict {
        failure: Failure::Refused,
        code,
        result_code: None,
    };
    let source = match error {
        StoreError::Backend(source) => source,
        StoreError::SettingsMismatch { .. } => return refused("storage.settings_mismatch"),
        StoreError::DuplicatePassage => return refused("storage.duplicate_passage"),
        StoreError::InvalidInput(_) => return refused("storage.invalid_input"),
        _ => return refused("storage.failed"),
    };
    if source.is::<DamagedVector>() {
        return refused("storage.damaged_vector");
    }
    if source.is::<MigrateError>() {
        return refused("storage.migration");
    }
    let Some(error) = source.downcast_ref::<sqlx::Error>() else {
        return refused("storage.failed");
    };
    let result_code = error
        .as_database_error()
        .and_then(|error| error.code())
        .and_then(|code| code.parse::<u32>().ok());
    // An extended code holds the primary one in its lowest byte.
    let primary = result_code.map(|code| code.to_le_bytes()[0]);
    let (failure, code) = match (error, primary) {
        (sqlx::Error::PoolTimedOut | sqlx::Error::PoolClosed, _) => {
            (Failure::Unavailable, "storage.no_connection")
        }
        (sqlx::Error::WorkerCrashed, _) => (Failure::Unavailable, "storage.worker_crashed"),
        (sqlx::Error::Io(_), _) | (_, Some(10)) => (Failure::Unavailable, "storage.io"),
        (_, Some(5 | 6)) => (Failure::Busy, "storage.busy"),
        (_, Some(3)) => (Failure::Unavailable, "storage.permission"),
        (_, Some(8)) => (Failure::Unavailable, "storage.read_only"),
        (_, Some(11 | 26)) => (Failure::Unavailable, "storage.damaged"),
        (_, Some(13)) => (Failure::Unavailable, "storage.disk_full"),
        (_, Some(14)) => (Failure::Unavailable, "storage.cannot_open"),
        (_, Some(19)) => (Failure::Refused, "storage.constraint"),
        _ => (Failure::Refused, "storage.failed"),
    };
    Verdict {
        failure,
        code,
        result_code,
    }
}

/// The error an operation ends with. A database still busy and a wait for a connection are both
/// timeouts.
fn outcome(error: CallError<StoreError>) -> StoreError {
    match error {
        CallError::Open => StoreError::Unavailable,
        CallError::TimedOut => StoreError::Timeout,
        CallError::Failed(error) => {
            let waited = matches!(&error, StoreError::Backend(source) if matches!(
                source.downcast_ref::<sqlx::Error>(),
                Some(sqlx::Error::PoolTimedOut)
            ));
            if waited || classify(&error).failure == Failure::Busy {
                StoreError::Timeout
            } else {
                error
            }
        }
    }
}

fn passage_failure(error: sqlx::Error) -> StoreError {
    if error
        .as_database_error()
        .is_some_and(|error| error.is_unique_violation())
    {
        return StoreError::DuplicatePassage;
    }
    failure(error)
}

fn migration_failure(error: MigrateError) -> StoreError {
    match error {
        MigrateError::Execute(error) | MigrateError::ExecuteMigration(error, _) => failure(error),
        error => StoreError::Backend(Box::new(error)),
    }
}

/// What a time limit does to the query it gives up on. It needs the pool, so it is in here.
///
/// The speed of the machine does not decide these tests: a query either has far more work left
/// than the test waits for, or would take minutes if it did not stop.
#[cfg(test)]
mod tests {
    use tokio::time::timeout;

    use super::*;

    /// Counts for seconds, and answers only at the end.
    const ONE_ROW: &str = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n
         WHERE i < 20000000) SELECT count(*) FROM n";
    /// Gives a row every 100,000 steps, and would go on for many minutes.
    const MANY_ROWS: &str = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n
         WHERE i < 2000000000) SELECT i FROM n WHERE i % 100000 = 0";

    /// A store with one connection, on which the query has just been given up at a short limit.
    async fn give_up(query: &'static str) -> (SqliteStore, tempfile::TempDir) {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let one = SqliteLimits {
            connections: 1,
            ..SqliteLimits::default()
        };
        let mut store = SqliteStore::open_with(&folder.path().join("ecta.db"), one.clone())
            .await
            .expect("opens");
        // Set after opening, so that connecting does not have to keep to it.
        store.calls = Arc::new(Resilient::new(Policy {
            total_timeout: Duration::from_millis(500),
            ..one.policy
        }));
        let result = store
            .calls
            .run("storage.test", classify, || async {
                sqlx::query(query)
                    .fetch_all(&store.pool)
                    .await
                    .map_err(failure)
            })
            .await;
        assert!(matches!(result, Err(CallError::TimedOut)));
        (store, folder)
    }

    /// Whether the connection answers within the time.
    async fn answers_within(store: &SqliteStore, limit: Duration) -> bool {
        let answer = sqlx::query("SELECT 1").execute(&store.pool);
        matches!(timeout(limit, answer).await, Ok(Ok(_)))
    }

    #[tokio::test]
    async fn a_query_given_up_before_its_first_row_keeps_its_connection_busy() {
        let (store, _folder) = give_up(ONE_ROW).await;
        assert!(!answers_within(&store, Duration::from_millis(100)).await);
        // It ends in the end, and the connection with it.
        while !answers_within(&store, Duration::from_secs(5)).await {}
    }

    #[tokio::test]
    async fn a_query_given_up_among_its_rows_stops() {
        let (store, _folder) = give_up(MANY_ROWS).await;
        assert!(answers_within(&store, Duration::from_secs(60)).await);
    }
}
