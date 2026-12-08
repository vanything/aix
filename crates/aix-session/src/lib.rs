#![forbid(unsafe_code)]
//! Session persistence adapters for aix.

pub mod store;

pub use store::sqlite::SqliteSessionStore;
