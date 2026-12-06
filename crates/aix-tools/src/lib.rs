#![forbid(unsafe_code)]
//! Primitive and composite tools for aix.

pub mod atom;
pub mod composite;
pub mod path;
pub mod registry;

pub use registry::{ToolProfile, ToolsOptions, build_registry};
