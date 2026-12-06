#![forbid(unsafe_code)]
//! Extension capabilities that sit above the read/write/execute primitives.

pub mod capability;
pub mod error;
pub mod extension;
pub mod net;
pub mod options;
pub mod policy;
pub mod ui;

pub use capability::{
    ExtensionCall, ExtensionCapability, ExtensionOutput, ExtensionRequest, ExtensionResource,
};
pub use error::ExtensionError;
pub use extension::{Extension, ExtensionRegistry};
pub use net::{HttpNet, NetRequest, NetResponse};
pub use options::{ExtensionsOptions, NetOptions, UiOptions};
pub use policy::{DefaultExtensionPolicy, ExtensionPolicy};
pub use ui::{NoopUi, UiOutput, UiRequest};
