#![forbid(unsafe_code)]
//! Configuration composition for aix.

pub mod error;
pub mod loader;
pub mod model;
pub mod paths;

pub use error::ConfigError;
pub use loader::load;
pub use model::AppConfig;
