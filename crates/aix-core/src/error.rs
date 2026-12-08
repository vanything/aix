use thiserror::Error;

use crate::primitive::PrimitiveError;

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ToolError {
    #[error("invalid tool arguments: {0}")]
    InvalidArguments(String),
    #[error("tool not found: {0}")]
    NotFound(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("tool failed: {0}")]
    Failed(String),
    #[error(transparent)]
    Primitive(#[from] PrimitiveError),
}

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ProviderError {
    #[error("provider request failed: {0}")]
    Request(String),
    #[error("provider stream failed: {0}")]
    Stream(String),
    #[error("unsupported provider: {0}")]
    Unsupported(String),
}

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum SessionError {
    #[error("session io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("session serialization error: {0}")]
    Serde(String),
    #[error("session not found: {0}")]
    NotFound(String),
    #[error("session store error: {0}")]
    Storage(String),
}

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum AgentError {
    #[error(transparent)]
    Provider(#[from] ProviderError),
    #[error(transparent)]
    Tool(#[from] ToolError),
    #[error(transparent)]
    Session(#[from] SessionError),
    #[error("maximum steps exceeded")]
    MaxStepsExceeded,
    #[error("cancelled")]
    Cancelled,
}
