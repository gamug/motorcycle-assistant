//! The SQLite adapter of the storage interfaces (`adr-005`), with the schema of `adr-015`.
//!
//! Every write is one transaction. The database work of an operation ends within the store's
//! timeout, except the commit of a write: it is never cut off, so that an error never stands for a
//! write that happened. SQLite's busy timeout bounds its wait for a lock, so a write can take up
//! to about twice the store's timeout. The same writes to a new database give a byte-identical
//! file.

use std::error::Error;
use std::future::Future;
use std::path::Path;
use std::time::Duration;

use ecta_core::{
    IndexSettings, Manual, ManualId, Match, Passage, PassageId, PassageStore, Scope, StoreError,
    VectorSearch, rank,
};
use sqlx::migrate::{MigrateError, Migrator};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions, SqliteRow};
use sqlx::{AssertSqlSafe, Row, Sqlite, SqliteConnection, Transaction};

static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

const TIMEOUT: Duration = Duration::from_secs(10);
const CONNECTIONS: u32 = 4;
/// SQLite's codes for a database or table that another connection has locked.
const LOCKED: [u8; 2] = [5, 6];

/// Whether sqlx's record of a migration still holds when it ran or how long it took.
const UNFIXED: &str = "installed_on <> '1970-01-01 00:00:00' OR execution_time <> 0";

/// Manuals, passages and vectors in one SQLite file.
#[derive(Debug, Clone)]
pub struct SqliteStore {
    pool: SqlitePool,
    timeout: Duration,
}

impl SqliteStore {
    /// Opens the database, creating it if there is none, and applies the missing migrations.
    pub async fn open(path: &Path) -> Result<Self, StoreError> {
        Self::open_with_timeout(path, TIMEOUT).await
    }

    /// Like [`SqliteStore::open`], with another timeout.
    pub async fn open_with_timeout(path: &Path, timeout: Duration) -> Result<Self, StoreError> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .foreign_keys(true)
            // While another connection holds a lock, SQLite retries with growing pauses.
            .busy_timeout(timeout)
            // Removed bytes are overwritten: removed text does not stay in the file, and what
            // varied between two runs, such as the time a migration took, leaves no trace.
            .pragma("secure_delete", "ON");
        let pool = SqlitePoolOptions::new()
            .max_connections(CONNECTIONS)
            .acquire_timeout(timeout)
            .connect_with(options)
            .await
            .map_err(failure)?;
        let store = Self { pool, timeout };
        if let Some(transaction) = store.within(store.migrate()).await? {
            transaction.commit().await.map_err(failure)?;
        }
        Ok(store)
    }

    /// Waits for the operations in progress and closes the database.
    pub async fn close(&self) {
        self.pool.close().await;
    }

    /// Applies the missing migrations. When that means writing, it returns the transaction to
    /// commit. A database that is up to date is only read, so it opens while another writes.
    async fn migrate(&self) -> Result<Option<Transaction<'static, Sqlite>>, StoreError> {
        if !self.needs_migration().await? {
            // Still checks that the database and the program agree on the migrations.
            MIGRATOR.run(&self.pool).await.map_err(migration_failure)?;
            return Ok(None);
        }
        // Under the write lock from the start, so that of two first openings the second waits and
        // then finds the work done.
        let mut transaction = self.writer().await?;
        MIGRATOR
            .run_direct(None, &mut *transaction, false)
            .await
            .map_err(migration_failure)?;
        // sqlx notes when each migration ran and how long it took. Nothing reads either, and
        // they would make two databases of the same writes differ.
        let fix = format!(
            "UPDATE _sqlx_migrations
             SET installed_on = '1970-01-01 00:00:00', execution_time = 0 WHERE {UNFIXED}"
        );
        sqlx::query(AssertSqlSafe(fix))
            .execute(&mut *transaction)
            .await
            .map_err(failure)?;
        Ok(Some(transaction))
    }

    /// Whether a migration is missing or its record has yet to be fixed.
    async fn needs_migration(&self) -> Result<bool, StoreError> {
        let table: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM sqlite_schema WHERE name = '_sqlx_migrations'",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(failure)?;
        if table == 0 {
            return Ok(true);
        }
        let query = format!("SELECT version, {UNFIXED} FROM _sqlx_migrations");
        let applied: Vec<(i64, bool)> = sqlx::query_as(AssertSqlSafe(query))
            .fetch_all(&self.pool)
            .await
            .map_err(failure)?;
        let missing = MIGRATOR.iter().any(|migration| {
            applied
                .iter()
                .all(|(version, _)| *version != migration.version)
        });
        Ok(missing || applied.iter().any(|(_, unfixed)| *unfixed))
    }

    async fn within<T>(
        &self,
        work: impl Future<Output = Result<T, StoreError>>,
    ) -> Result<T, StoreError> {
        tokio::time::timeout(self.timeout, work)
            .await
            .unwrap_or(Err(StoreError::Timeout))
    }

    /// A transaction that takes the write lock at once, so it cannot fail halfway for want of it.
    async fn writer(&self) -> Result<Transaction<'static, Sqlite>, StoreError> {
        self.pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(failure)
    }
}

impl PassageStore for SqliteStore {
    async fn replace_manual(
        &self,
        settings: &IndexSettings,
        manual: &Manual,
    ) -> Result<(), StoreError> {
        settings.check_manual(manual)?;
        let transaction = self
            .within(async {
                let mut transaction = self.writer().await?;
                record(&mut transaction, settings).await?;
                write(&mut transaction, manual).await?;
                Ok(transaction)
            })
            .await?;
        // Outside the timeout: giving up on a commit would not say whether it happened.
        transaction.commit().await.map_err(failure)
    }

    async fn remove_manual(&self, id: &ManualId) -> Result<bool, StoreError> {
        let (transaction, removed) = self
            .within(async {
                let mut transaction = self.writer().await?;
                let removed = delete(&mut transaction, id).await?;
                Ok((transaction, removed))
            })
            .await?;
        transaction.commit().await.map_err(failure)?;
        Ok(removed)
    }

    async fn passage(&self, id: &PassageId) -> Result<Option<Passage>, StoreError> {
        self.within(async {
            let row = sqlx::query(
                "SELECT text, ocr FROM passage WHERE manual_id = ? AND page = ? AND chunk = ?",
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
        settings.check_vector(vector)?;
        let entry = match scope {
            Scope::General => None,
            Scope::CatalogEntry(entry) => Some(entry.as_str()),
        };
        let rows = self
            .within(async {
                // One transaction, so the settings and the vectors are of the same moment.
                let mut transaction = self.pool.begin().await.map_err(failure)?;
                if let Some(stored) = stored_settings(&mut transaction).await? {
                    settings.check_stored(&stored)?;
                }
                sqlx::query(
                    "SELECT v.manual_id, v.page, v.chunk, v.data
                     FROM passage_vector AS v JOIN manual AS m ON m.id = v.manual_id
                     WHERE m.general = 1 OR EXISTS (
                         SELECT 1 FROM manual_motorcycle AS mm
                         WHERE mm.manual_id = m.id AND mm.catalog_entry_id = ?)",
                )
                .bind(entry)
                .fetch_all(&mut *transaction)
                .await
                .map_err(failure)
            })
            .await?;
        let candidates = rows
            .iter()
            .map(|row| candidate(row, settings))
            .collect::<Result<Vec<_>, _>>()?;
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
        return Err(StoreError::Backend("a stored vector cannot be used".into()));
    }
    Ok((id, vector))
}

/// A lock that outlasted the busy timeout and a wait for a connection are both timeouts.
fn failure(error: sqlx::Error) -> StoreError {
    let locked = error
        .as_database_error()
        .and_then(|error| error.code())
        // An extended code holds the primary one in its lowest byte.
        .and_then(|code| code.parse::<u32>().ok())
        .is_some_and(|code| LOCKED.contains(&(code.to_le_bytes()[0])));
    if locked || matches!(error, sqlx::Error::PoolTimedOut) {
        return StoreError::Timeout;
    }
    StoreError::Backend(Box::new(error) as Box<dyn Error + Send + Sync>)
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
        MigrateError::Execute(error) => failure(error),
        error => StoreError::Backend(Box::new(error)),
    }
}
