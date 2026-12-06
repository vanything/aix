use thiserror::Error;

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum PrimitiveError {
    #[error("permission denied: {0}")]
    Denied(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("path escapes workspace: {0}")]
    Escaped(String),
    #[error("unsupported capability: {0}")]
    Unsupported(String),
    #[error("primitive failed: {0}")]
    Failed(String),
    #[error("cancelled")]
    Cancelled,
}
