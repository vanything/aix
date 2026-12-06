use thiserror::Error;

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum SandboxError {
    #[error("sandbox unavailable: {0}")]
    Unavailable(String),
    #[error("sandbox failed: {0}")]
    Failed(String),
}
