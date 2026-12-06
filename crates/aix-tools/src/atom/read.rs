use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use aix_core::tool::typed::schema_of;
use aix_core::tool::{Tool, ToolContext, ToolError, ToolOutput};

use crate::path::resolve_within;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ReadArgs {
    pub path: String,
    #[serde(default)]
    pub offset: Option<usize>,
    #[serde(default)]
    pub limit: Option<usize>,
}

pub struct ReadTool {
    parameters: Value,
}

impl ReadTool {
    pub fn new() -> Self {
        Self {
            parameters: schema_of::<ReadArgs>(),
        }
    }
}

impl Default for ReadTool {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Tool for ReadTool {
    fn name(&self) -> &'static str {
        "read"
    }

    fn description(&self) -> &'static str {
        "Read a file or list a directory."
    }

    fn parameters(&self) -> &Value {
        &self.parameters
    }

    async fn invoke(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: ReadArgs = serde_json::from_value(args)
            .map_err(|error| ToolError::InvalidArguments(error.to_string()))?;
        let path = resolve_within(&ctx.cwd, &args.path)?;
        let metadata = tokio::fs::metadata(&path).await?;
        if metadata.is_dir() {
            let mut entries = tokio::fs::read_dir(&path).await?;
            let mut names = Vec::new();
            while let Some(entry) = entries.next_entry().await? {
                names.push(entry.file_name().to_string_lossy().to_string());
            }
            names.sort();
            Ok(ToolOutput::ok(names.join("\n")))
        } else {
            let content = tokio::fs::read_to_string(&path).await?;
            let offset = args.offset.unwrap_or(0);
            let limit = args.limit.unwrap_or(usize::MAX);
            let selected: Vec<&str> = content.lines().skip(offset).take(limit).collect();
            Ok(ToolOutput::ok(selected.join("\n")))
        }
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
    async fn reads_a_slice_of_a_file() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("a.txt"), "l1\nl2\nl3\n")
            .await
            .unwrap();
        let output = ReadTool::new()
            .invoke(
                &context(dir.path()),
                serde_json::json!({"path": "a.txt", "offset": 1, "limit": 1}),
            )
            .await
            .unwrap();
        assert_eq!(output.content, "l2");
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
        let output = ReadTool::new()
            .invoke(&context(dir.path()), serde_json::json!({"path": "."}))
            .await
            .unwrap();
        assert_eq!(output.content, "a.txt\nb.txt");
    }
}
