use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rusqlite::Connection;

use crate::error::DbError;
use crate::migrate;

const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
    path: PathBuf,
}

impl Database {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, DbError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut conn = Connection::open(path)?;
        conn.busy_timeout(BUSY_TIMEOUT)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        migrate::apply(&mut conn)?;
        tracing::debug!(path = %path.display(), "opened sqlite database");
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            path: path.to_path_buf(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub async fn run<T, F>(&self, f: F) -> Result<T, DbError>
    where
        F: FnOnce(&mut Connection) -> Result<T, DbError> + Send + 'static,
        T: Send + 'static,
    {
        let conn = self.conn.clone();
        tokio::task::spawn_blocking(move || with_connection(&conn, f))
            .await
            .map_err(|error| DbError::Task(error.to_string()))?
    }

    pub fn with_connection<T>(
        &self,
        f: impl FnOnce(&mut Connection) -> Result<T, DbError>,
    ) -> Result<T, DbError> {
        with_connection(&self.conn, f)
    }
}

fn with_connection<T>(
    conn: &Arc<Mutex<Connection>>,
    f: impl FnOnce(&mut Connection) -> Result<T, DbError>,
) -> Result<T, DbError> {
    let mut guard = conn.lock().map_err(|_| DbError::LockPoisoned)?;
    f(&mut guard)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scalar(conn: &Connection, sql: &str) -> i64 {
        conn.query_row(sql, [], |row| row.get(0)).unwrap()
    }

    #[test]
    fn opens_the_database_and_creates_the_schema() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("aix.db");
        let db = Database::open(&path).unwrap();

        assert_eq!(db.path(), path);
        db.with_connection(|conn| {
            assert_eq!(scalar(conn, "PRAGMA user_version"), 1);
            let tables = conn
                .query_row(
                    "SELECT count(*) FROM sqlite_master WHERE type = 'table' \
                     AND name IN ('session', 'message', 'audit')",
                    [],
                    |row| row.get::<_, i64>(0),
                )
                .unwrap();
            assert_eq!(tables, 3);
            let mode: String = conn
                .query_row("PRAGMA journal_mode", [], |row| row.get(0))
                .unwrap();
            assert_eq!(mode, "wal");
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn reopening_keeps_data_and_does_not_reapply_migrations() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("aix.db");
        let db = Database::open(&path).unwrap();
        db.with_connection(|conn| {
            conn.execute(
                "INSERT INTO session (id, project, directory, time_created, time_updated) \
                 VALUES ('s1', 'p', 'd', 1, 1)",
                [],
            )?;
            Ok(())
        })
        .unwrap();
        drop(db);

        let db = Database::open(&path).unwrap();
        db.with_connection(|conn| {
            assert_eq!(scalar(conn, "PRAGMA user_version"), 1);
            assert_eq!(scalar(conn, "SELECT count(*) FROM session"), 1);
            Ok(())
        })
        .unwrap();
    }

    #[tokio::test]
    async fn run_executes_on_a_blocking_thread() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(dir.path().join("aix.db")).unwrap();
        let caller = std::thread::current().id();

        let (value, worker) = db
            .run(|conn| {
                let value = conn.query_row("SELECT 1 + 1", [], |row| row.get::<_, i64>(0))?;
                Ok((value, std::thread::current().id()))
            })
            .await
            .unwrap();

        assert_eq!(value, 2);
        assert_ne!(worker, caller);
    }
}
