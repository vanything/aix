use thiserror::Error;

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum DbError {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("database io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("database migration failed: {0}")]
    Migration(String),
    #[error("database connection lock is poisoned")]
    LockPoisoned,
    #[error("database task failed: {0}")]
    Task(String),
}
