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
pub struct PatchEdit {
    pub old: String,
    pub new: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ApplyPatchArgs {
    pub path: String,
    pub edits: Vec<PatchEdit>,
}

pub struct ApplyPatchTool {
    kernel: Arc<Kernel>,
    parameters: Value,
}

impl ApplyPatchTool {
    pub fn new(kernel: Arc<Kernel>) -> Self {
        Self {
            kernel,
            parameters: schema_of::<ApplyPatchArgs>(),
        }
    }
}

#[async_trait]
impl Tool for ApplyPatchTool {
    fn name(&self) -> &'static str {
        "apply_patch"
    }

    fn description(&self) -> &'static str {
        "Apply one or more exact string replacements to a file atomically."
    }

    fn parameters(&self) -> &Value {
        &self.parameters
    }

    async fn invoke(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: ApplyPatchArgs = serde_json::from_value(args)
            .map_err(|error| ToolError::InvalidArguments(error.to_string()))?;
        if args.edits.is_empty() {
            return Err(ToolError::InvalidArguments(
                "edits must not be empty".to_string(),
            ));
        }

        let path = PathBuf::from(&args.path);
        let read = self
            .kernel
            .read(ReadRequest {
                path: path.clone(),
                offset: 0,
                limit: Some(usize::MAX),
                column: 0,
            })
            .await?;

        let mut content = match read {
            ReadOutput::Text { content, truncated } => {
                if truncated {
                    return Err(ToolError::Failed(
                        "file is too large to patch safely".to_string(),
                    ));
                }
                content
            }
            _ => {
                return Err(ToolError::Failed(
                    "apply_patch requires a text file".to_string(),
                ));
            }
        };

        for edit in &args.edits {
            if !content.contains(&edit.old) {
                return Err(ToolError::Failed(format!(
                    "old text not found: {}",
                    edit.old
                )));
            }
            content = content.replacen(&edit.old, &edit.new, 1);
        }

        let written = self
            .kernel
            .write(WriteRequest {
                path: path.clone(),
                content: content.into_bytes(),
                append: false,
            })
            .await?;

        Ok(ToolOutput::ok(format!(
            "applied {} edit(s) to {}",
            args.edits.len(),
            path.display()
        ))
        .with_metadata(serde_json::json!({
            "path": path.display().to_string(),
            "edits": args.edits.len(),
            "bytes_written": written.bytes_written,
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
    async fn applies_multiple_edits() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("a.txt"), "one two three")
            .await
            .unwrap();
        let tool = ApplyPatchTool::new(crate::test_support::kernel(dir.path()));

        let output = tool
            .invoke(
                &context(dir.path()),
                serde_json::json!({
                    "path": "a.txt",
                    "edits": [
                        {"old": "one", "new": "1"},
                        {"old": "three", "new": "3"}
                    ]
                }),
            )
            .await
            .unwrap();

        assert_eq!(output.metadata["edits"].as_u64(), Some(2));
        assert_eq!(
            tokio::fs::read_to_string(dir.path().join("a.txt"))
                .await
                .unwrap(),
            "1 two 3"
        );
    }

    #[tokio::test]
    async fn missing_text_does_not_write() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("a.txt"), "original")
            .await
            .unwrap();
        let tool = ApplyPatchTool::new(crate::test_support::kernel(dir.path()));

        let result = tool
            .invoke(
                &context(dir.path()),
                serde_json::json!({
                    "path": "a.txt",
                    "edits": [{"old": "missing", "new": "x"}]
                }),
            )
            .await;
        assert!(result.is_err());
        assert_eq!(
            tokio::fs::read_to_string(dir.path().join("a.txt"))
                .await
                .unwrap(),
            "original"
        );
    }
}
