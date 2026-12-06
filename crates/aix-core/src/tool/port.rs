use std::path::PathBuf;

use async_trait::async_trait;
use serde_json::Value;

use crate::cancel::CancelToken;
use crate::error::ToolError;

use super::types::ToolOutput;

#[derive(Debug, Clone, Default)]
pub struct ToolContext {
    pub cwd: PathBuf,
    pub session_id: Option<String>,
    pub cancel: CancelToken,
}

#[async_trait]
pub trait Tool: Send + Sync {
    fn name(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn parameters(&self) -> &Value;
    async fn invoke(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError>;
}
