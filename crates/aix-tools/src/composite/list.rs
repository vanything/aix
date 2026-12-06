use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use aix_core::tool::typed::schema_of;
use aix_core::tool::{Tool, ToolContext, ToolError, ToolOutput};

use crate::path::resolve_within;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListArgs {
    pub path: String,
}

pub struct ListTool {
    parameters: Value,
}

impl ListTool {
    pub fn new() -> Self {
        Self {
            parameters: schema_of::<ListArgs>(),
        }
    }
}

impl Default for ListTool {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Tool for ListTool {
    fn name(&self) -> &'static str {
        "list"
    }

    fn description(&self) -> &'static str {
        "List the entries of a directory."
    }

    fn parameters(&self) -> &Value {
        &self.parameters
    }

    async fn invoke(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: ListArgs = serde_json::from_value(args)
            .map_err(|error| ToolError::InvalidArguments(error.to_string()))?;
        let path = resolve_within(&ctx.cwd, &args.path)?;
        let mut entries = tokio::fs::read_dir(&path).await?;
        let mut names = Vec::new();
        while let Some(entry) = entries.next_entry().await? {
            names.push(entry.file_name().to_string_lossy().to_string());
        }
        names.sort();
        Ok(ToolOutput::ok(names.join("\n")))
    }
}
