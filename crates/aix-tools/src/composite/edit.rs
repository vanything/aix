use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use aix_core::tool::typed::schema_of;
use aix_core::tool::{Tool, ToolContext, ToolError, ToolOutput};

use crate::path::resolve_within;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EditArgs {
    pub path: String,
    pub old: String,
    pub new: String,
}

pub struct EditTool {
    parameters: Value,
}

impl EditTool {
    pub fn new() -> Self {
        Self {
            parameters: schema_of::<EditArgs>(),
        }
    }
}

impl Default for EditTool {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Tool for EditTool {
    fn name(&self) -> &'static str {
        "edit"
    }

    fn description(&self) -> &'static str {
        "Replace an exact string in a file once."
    }

    fn parameters(&self) -> &Value {
        &self.parameters
    }

    async fn invoke(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: EditArgs = serde_json::from_value(args)
            .map_err(|error| ToolError::InvalidArguments(error.to_string()))?;
        let path = resolve_within(&ctx.cwd, &args.path)?;
        let content = tokio::fs::read_to_string(&path).await?;
        if !content.contains(&args.old) {
            return Err(ToolError::Failed("old text not found".to_string()));
        }
        let updated = content.replacen(&args.old, &args.new, 1);
        tokio::fs::write(&path, updated.as_bytes()).await?;
        Ok(ToolOutput::ok(format!("edited {}", path.display())))
    }
}
