#![forbid(unsafe_code)]
//! Configuration composition for aix.

pub mod bootstrap;
pub mod error;
pub mod loader;
pub mod model;
pub mod paths;
pub mod save;

pub use bootstrap::{ensure_defaults, ensure_defaults_at};
pub use error::ConfigError;
pub use loader::load;
pub use model::AppConfig;
pub use save::{save_global_providers, save_providers_to};
