#![forbid(unsafe_code)]
//! SQLite storage foundation for aix: connections, pragmas, and schema migrations.

mod migrate;

pub mod database;
pub mod error;

pub use database::Database;
pub use error::DbError;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct StorageOptions {
    pub path: Option<std::path::PathBuf>,
}
