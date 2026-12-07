#![forbid(unsafe_code)]
//! Operating-system adapters for the read/write/execute primitives.

pub mod fs;
pub mod process;

pub use fs::{FsSearch, OsRead, OsWrite};
pub use process::OsExec;
