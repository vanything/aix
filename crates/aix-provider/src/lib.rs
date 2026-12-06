#![forbid(unsafe_code)]
//! LLM provider adapters for aix.

pub mod openai;
pub mod registry;
pub mod sse;

pub use registry::{ProviderOptions, build_provider};
