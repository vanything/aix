use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use aix_core::primitive::{Kernel, ReadOutput, ReadRequest, WriteRequest};
use aix_core::tool::typed::schema_of;
use aix_core::tool::{Tool, ToolContext, ToolError, ToolOutput};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EditArgs {
    pub path: String,
    pub old: String,
    pub new: String,
}

pub struct EditTool {
    kernel: Arc<Kernel>,
    parameters: Value,
}

impl EditTool {
    pub fn new(kernel: Arc<Kernel>) -> Self {
        Self {
            kernel,
            parameters: schema_of::<EditArgs>(),
        }
    }
}

#[async_trait]
impl Tool for EditTool {
    fn name(&self) -> &'static str {
        "edit"
    }

    fn description(&self) -> &'static str {
        "Replace an exact string in a text file once."
    }

    fn parameters(&self) -> &Value {
        &self.parameters
    }

    async fn invoke(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: EditArgs = serde_json::from_value(args)
            .map_err(|error| ToolError::InvalidArguments(error.to_string()))?;
        let path = PathBuf::from(&args.path);

        let read = self
            .kernel
            .read(ReadRequest {
                path: path.clone(),
                offset: 0,
                limit: None,
                column: 0,
            })
            .await?;

        let content = match read {
            ReadOutput::Text { content, truncated } => {
                if truncated {
                    return Err(ToolError::Failed(
                        "file is too large to edit safely".to_string(),
                    ));
                }
                content
            }
            _ => return Err(ToolError::Failed("edit requires a text file".to_string())),
        };

        if !content.contains(&args.old) {
            return Err(ToolError::Failed("old text not found".to_string()));
        }
        let updated = content.replacen(&args.old, &args.new, 1);

        self.kernel
            .write(WriteRequest {
                path: path.clone(),
                content: updated.into_bytes(),
                append: false,
            })
            .await?;
        Ok(ToolOutput::ok(format!("edited {}", path.display())))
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
    async fn replaces_the_first_match() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("a.txt"), "foo bar foo")
            .await
            .unwrap();
        let tool = EditTool::new(crate::test_support::kernel(dir.path()));
        tool.invoke(
            &context(dir.path()),
            serde_json::json!({"path": "a.txt", "old": "foo", "new": "baz"}),
        )
        .await
        .unwrap();
        let content = tokio::fs::read_to_string(dir.path().join("a.txt"))
            .await
            .unwrap();
        assert_eq!(content, "baz bar foo");
    }

    #[tokio::test]
    async fn fails_when_old_text_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("a.txt"), "foo")
            .await
            .unwrap();
        let tool = EditTool::new(crate::test_support::kernel(dir.path()));
        let result = tool
            .invoke(
                &context(dir.path()),
                serde_json::json!({"path": "a.txt", "old": "missing", "new": "x"}),
            )
            .await;
        assert!(result.is_err());
    }
}
