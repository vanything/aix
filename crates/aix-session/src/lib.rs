#![forbid(unsafe_code)]
//! Session persistence adapters for aix.

pub mod store;

pub use store::jsonl::JsonlSessionStore;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct SessionOptions {
    pub dir: Option<std::path::PathBuf>,
}
