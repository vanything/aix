use std::time::Duration;

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use aix_core::tool::typed::schema_of;
use aix_core::tool::{Tool, ToolContext, ToolError, ToolOutput};

use crate::path::resolve_within;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ExecArgs {
    pub command: String,
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default)]
    pub timeout_secs: Option<u64>,
}

pub struct ExecTool {
    parameters: Value,
}

impl ExecTool {
    pub fn new() -> Self {
        Self {
            parameters: schema_of::<ExecArgs>(),
        }
    }
}

impl Default for ExecTool {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Tool for ExecTool {
    fn name(&self) -> &'static str {
        "exec"
    }

    fn description(&self) -> &'static str {
        "Run a shell command and capture its output."
    }

    fn parameters(&self) -> &Value {
        &self.parameters
    }

    async fn invoke(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: ExecArgs = serde_json::from_value(args)
            .map_err(|error| ToolError::InvalidArguments(error.to_string()))?;

        let mut command = if cfg!(windows) {
            let mut command = tokio::process::Command::new("cmd");
            command.arg("/C").arg(&args.command);
            command
        } else {
            let mut command = tokio::process::Command::new("sh");
            command.arg("-c").arg(&args.command);
            command
        };

        if let Some(cwd) = &args.cwd {
            command.current_dir(resolve_within(&ctx.cwd, cwd)?);
        } else {
            command.current_dir(&ctx.cwd);
        }

        let timeout = Duration::from_secs(args.timeout_secs.unwrap_or(60));
        let output = tokio::time::timeout(timeout, command.output())
            .await
            .map_err(|_| ToolError::Failed("command timed out".to_string()))??;

        let mut content = String::from_utf8_lossy(&output.stdout).into_owned();
        if !output.stderr.is_empty() {
            content.push_str("\n[stderr]\n");
            content.push_str(&String::from_utf8_lossy(&output.stderr));
        }
        content.push_str(&format!("\n[exit] {}", output.status.code().unwrap_or(-1)));

        Ok(ToolOutput {
            content,
            is_error: !output.status.success(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn captures_stdout_and_exit_code() {
        let ctx = ToolContext {
            cwd: std::env::temp_dir(),
            session_id: None,
        };
        let output = ExecTool::new()
            .invoke(&ctx, serde_json::json!({"command": "echo hello"}))
            .await
            .unwrap();
        assert!(output.content.contains("hello"));
        assert!(output.content.contains("[exit] 0"));
        assert!(!output.is_error);
    }
}
