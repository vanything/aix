use thiserror::Error;

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ExtensionError {
    #[error("extension failed: {0}")]
    Failed(String),
    #[error("unsupported capability: {0}")]
    Unsupported(String),
}
