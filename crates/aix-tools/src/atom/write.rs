use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use aix_core::primitive::{Kernel, WriteRequest};
use aix_core::tool::typed::schema_of;
use aix_core::tool::{Tool, ToolContext, ToolError, ToolOutput};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct WriteArgs {
    pub path: String,
    pub content: String,
    #[serde(default)]
    pub append: bool,
}

pub struct WriteTool {
    kernel: Arc<Kernel>,
    parameters: Value,
}

impl WriteTool {
    pub fn new(kernel: Arc<Kernel>) -> Self {
        Self {
            kernel,
            parameters: schema_of::<WriteArgs>(),
        }
    }
}

#[async_trait]
impl Tool for WriteTool {
    fn name(&self) -> &'static str {
        "write"
    }

    fn description(&self) -> &'static str {
        "Create or overwrite a text file, or append to it."
    }

    fn parameters(&self) -> &Value {
        &self.parameters
    }

    async fn invoke(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: WriteArgs = serde_json::from_value(args)
            .map_err(|error| ToolError::InvalidArguments(error.to_string()))?;
        let path = PathBuf::from(args.path);
        let output = self
            .kernel
            .write(WriteRequest {
                path: path.clone(),
                content: args.content.into_bytes(),
                append: args.append,
            })
            .await?;
        Ok(ToolOutput::ok(format!(
            "wrote {} bytes to {}",
            output.bytes_written,
            path.display()
        ))
        .with_metadata(serde_json::json!({
            "bytes_written": output.bytes_written,
            "path": path.display().to_string(),
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context(dir: &std::path::Path) -> ToolContext {
        ToolContext {
            cwd: dir.to_path_buf(),
            ..ToolContext::default()
        }
    }

    #[tokio::test]
    async fn writes_and_appends() {
        let dir = tempfile::tempdir().unwrap();
        let tool = WriteTool::new(crate::test_support::kernel(dir.path()));
        let first = tool
            .invoke(
                &context(dir.path()),
                serde_json::json!({"path": "nested/a.txt", "content": "one"}),
            )
            .await
            .unwrap();
        assert_eq!(first.metadata["bytes_written"].as_u64(), Some(3));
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
