use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use aix_core::primitive::{Kernel, ReadOutput, ReadRequest};
use aix_core::tool::typed::schema_of;
use aix_core::tool::{Tool, ToolContext, ToolError, ToolOutput};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ReadArgs {
    pub path: String,
    #[serde(default)]
    pub offset: Option<usize>,
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub column: Option<usize>,
}

pub struct ReadTool {
    kernel: Arc<Kernel>,
    parameters: Value,
}

impl ReadTool {
    pub fn new(kernel: Arc<Kernel>) -> Self {
        Self {
            kernel,
            parameters: schema_of::<ReadArgs>(),
        }
    }
}

#[async_trait]
impl Tool for ReadTool {
    fn name(&self) -> &'static str {
        "read"
    }

    fn description(&self) -> &'static str {
        "Read a text file with an optional line offset and limit, or list a directory."
    }

    fn parameters(&self) -> &Value {
        &self.parameters
    }

    async fn invoke(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: ReadArgs = serde_json::from_value(args)
            .map_err(|error| ToolError::InvalidArguments(error.to_string()))?;
        let output = self
            .kernel
            .read(ReadRequest {
                path: PathBuf::from(args.path),
                offset: args.offset.unwrap_or(0),
                limit: args.limit,
                column: args.column.unwrap_or(0),
            })
            .await?;

        match output {
            ReadOutput::Text { content, truncated } => {
                if truncated {
                    Ok(
                        ToolOutput::ok(format!("{content}\n[truncated]")).with_metadata(
                            serde_json::json!({
                                "kind": "text",
                                "truncated": true,
                            }),
                        ),
                    )
                } else {
                    Ok(ToolOutput::ok(content).with_metadata(serde_json::json!({
                        "kind": "text",
                        "truncated": false,
                    })))
                }
            }
            ReadOutput::Directory { entries } => {
                let count = entries.len();
                Ok(ToolOutput::ok(
                    entries
                        .into_iter()
                        .map(|entry| entry.name)
                        .collect::<Vec<_>>()
                        .join("\n"),
                )
                .with_metadata(serde_json::json!({
                    "kind": "directory",
                    "entries": count,
                })))
            }
            _ => Err(ToolError::Failed("unexpected read output".to_string())),
        }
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
    async fn reads_a_slice_of_a_file() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("a.txt"), "l1\nl2\nl3\n")
            .await
            .unwrap();
        let tool = ReadTool::new(crate::test_support::kernel(dir.path()));
        let output = tool
            .invoke(
                &context(dir.path()),
                serde_json::json!({"path": "a.txt", "offset": 1, "limit": 1}),
            )
            .await
            .unwrap();
        assert_eq!(output.content, "l2");
        assert_eq!(output.metadata["kind"].as_str(), Some("text"));
    }

    #[tokio::test]
    async fn lists_a_directory() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("b.txt"), "b")
            .await
            .unwrap();
        tokio::fs::write(dir.path().join("a.txt"), "a")
            .await
            .unwrap();
        let tool = ReadTool::new(crate::test_support::kernel(dir.path()));
        let output = tool
            .invoke(&context(dir.path()), serde_json::json!({"path": "."}))
            .await
            .unwrap();
        assert_eq!(output.content, "a.txt\nb.txt");
    }
}
