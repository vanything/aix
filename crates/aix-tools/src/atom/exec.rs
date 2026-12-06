use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use aix_core::primitive::{ExecRequest, Kernel};
use aix_core::tool::typed::schema_of;
use aix_core::tool::{Tool, ToolContext, ToolError, ToolOutput};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ExecArgs {
    pub command: String,
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default)]
    pub timeout_secs: Option<u64>,
}

pub struct ExecTool {
    kernel: Arc<Kernel>,
    parameters: Value,
}

impl ExecTool {
    pub fn new(kernel: Arc<Kernel>) -> Self {
        Self {
            kernel,
            parameters: schema_of::<ExecArgs>(),
        }
    }
}

#[async_trait]
impl Tool for ExecTool {
    fn name(&self) -> &'static str {
        "exec"
    }

    fn description(&self) -> &'static str {
        "Run a shell command and capture bounded stdout, stderr, and the exit code."
    }

    fn parameters(&self) -> &Value {
        &self.parameters
    }

    async fn invoke(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: ExecArgs = serde_json::from_value(args)
            .map_err(|error| ToolError::InvalidArguments(error.to_string()))?;
        let output = self
            .kernel
            .execute(ExecRequest {
                command: args.command,
                cwd: args.cwd.map(PathBuf::from),
                timeout_secs: args.timeout_secs.unwrap_or(60),
                cancel: ctx.cancel.clone(),
            })
            .await?;

        let mut content = output.stdout;
        if output.stdout_truncated {
            content.push_str("\n[stdout truncated]");
        }
        if !output.stderr.is_empty() {
            content.push_str("\n[stderr]\n");
            content.push_str(&output.stderr);
            if output.stderr_truncated {
                content.push_str("\n[stderr truncated]");
            }
        }
        content.push_str(&format!("\n[exit] {}", output.exit_code.unwrap_or(-1)));

        Ok(ToolOutput {
            content,
            is_error: output.exit_code != Some(0),
            metadata: serde_json::json!({
                "exit_code": output.exit_code,
                "stdout_truncated": output.stdout_truncated,
                "stderr_truncated": output.stderr_truncated,
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn captures_stdout_and_exit_code() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ToolContext {
            cwd: dir.path().to_path_buf(),
            ..ToolContext::default()
        };
        let tool = ExecTool::new(crate::test_support::kernel(dir.path()));
        let output = tool
            .invoke(&ctx, serde_json::json!({"command": "echo hello"}))
            .await
            .unwrap();
        assert!(output.content.contains("hello"));
        assert!(output.content.contains("[exit] 0"));
        assert!(!output.is_error);
        assert_eq!(output.metadata["exit_code"].as_i64(), Some(0));
    }
}
