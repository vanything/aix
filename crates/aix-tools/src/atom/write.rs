use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;
use tokio::io::AsyncWriteExt;

use aix_core::tool::typed::schema_of;
use aix_core::tool::{Tool, ToolContext, ToolError, ToolOutput};

use crate::path::resolve_within;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct WriteArgs {
    pub path: String,
    pub content: String,
    #[serde(default)]
    pub append: bool,
}

pub struct WriteTool {
    parameters: Value,
}

impl WriteTool {
    pub fn new() -> Self {
        Self {
            parameters: schema_of::<WriteArgs>(),
        }
    }
}

impl Default for WriteTool {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Tool for WriteTool {
    fn name(&self) -> &'static str {
        "write"
    }

    fn description(&self) -> &'static str {
        "Create or modify a file, optionally appending."
    }

    fn parameters(&self) -> &Value {
        &self.parameters
    }

    async fn invoke(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: WriteArgs = serde_json::from_value(args)
            .map_err(|error| ToolError::InvalidArguments(error.to_string()))?;
        let path = resolve_within(&ctx.cwd, &args.path)?;
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        if args.append {
            let mut file = tokio::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .await?;
            file.write_all(args.content.as_bytes()).await?;
        } else {
            tokio::fs::write(&path, args.content.as_bytes()).await?;
        }
        Ok(ToolOutput::ok(format!(
            "wrote {} bytes to {}",
            args.content.len(),
            path.display()
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context(dir: &std::path::Path) -> ToolContext {
        ToolContext {
            cwd: dir.to_path_buf(),
            session_id: None,
        }
    }

    #[tokio::test]
    async fn writes_and_appends() {
        let dir = tempfile::tempdir().unwrap();
        let tool = WriteTool::new();
        tool.invoke(
            &context(dir.path()),
            serde_json::json!({"path": "nested/a.txt", "content": "one"}),
        )
        .await
        .unwrap();
        tool.invoke(
            &context(dir.path()),
            serde_json::json!({"path": "nested/a.txt", "content": "-two", "append": true}),
        )
        .await
        .unwrap();
        let content = tokio::fs::read_to_string(dir.path().join("nested/a.txt"))
            .await
            .unwrap();
        assert_eq!(content, "one-two");
    }
}
