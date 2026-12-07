use std::path::PathBuf;
use std::sync::Arc;

use schemars::JsonSchema;
use serde::Deserialize;

use aix_core::primitive::{Action, ExecRequest, Kernel, PrimitiveRequest};
use aix_core::tool::{Command, ToolContext, ToolError};

use crate::command::{Entry, entry};
use crate::render::render;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ExecArgs {
    /// Shell command to run.
    pub command: String,
    /// Working directory, resolved against the workspace.
    #[serde(default)]
    pub cwd: Option<String>,
    /// Text piped to the command's standard input.
    #[serde(default)]
    pub stdin: Option<String>,
    /// Timeout in seconds. Defaults to 60.
    #[serde(default)]
    pub timeout_secs: Option<u64>,
}

pub fn commands(kernel: &Arc<Kernel>) -> Vec<Entry> {
    vec![entry(
        Command {
            name: "exec",
            description: "Run a shell command and capture bounded stdout, stderr, and the exit code.",
            action: Action::Run,
            bind: exec_bind,
        },
        kernel,
        render,
    )]
}

fn exec_bind(ctx: &ToolContext, args: ExecArgs) -> Result<PrimitiveRequest, ToolError> {
    Ok(PrimitiveRequest::Execute(ExecRequest {
        command: args.command,
        cwd: args.cwd.map(PathBuf::from),
        timeout_secs: args.timeout_secs.unwrap_or(60),
        stdin: args.stdin.map(String::into_bytes),
        cancel: ctx.cancel.clone(),
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::registry::{ToolProfile, build_registry};
    use crate::test_support;

    fn context(dir: &std::path::Path) -> ToolContext {
        ToolContext {
            cwd: dir.to_path_buf(),
            ..ToolContext::default()
        }
    }

    #[tokio::test]
    async fn captures_stdout_and_exit_code() {
        let dir = tempfile::tempdir().unwrap();
        let registry = build_registry(ToolProfile::Minimal, test_support::kernel(dir.path()));
        let output = registry
            .get("exec")
            .unwrap()
            .invoke(&context(dir.path()), json!({"command": "echo hello"}))
            .await
            .unwrap();
        assert!(output.content.contains("hello"));
        assert!(output.content.contains("[exit] 0"));
        assert!(!output.is_error);
        assert_eq!(output.metadata["exit_code"].as_i64(), Some(0));
    }

    #[tokio::test]
    async fn honors_the_requested_working_directory() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::create_dir_all(dir.path().join("nested"))
            .await
            .unwrap();
        let registry = build_registry(ToolProfile::Minimal, test_support::kernel(dir.path()));
        let command = if cfg!(windows) { "cd" } else { "pwd" };
        let output = registry
            .get("exec")
            .unwrap()
            .invoke(
                &context(dir.path()),
                json!({"command": command, "cwd": "nested"}),
            )
            .await
            .unwrap();
        assert!(output.content.contains("nested"));
    }

    #[tokio::test]
    async fn feeds_standard_input() {
        let dir = tempfile::tempdir().unwrap();
        let registry = build_registry(ToolProfile::Minimal, test_support::kernel(dir.path()));
        let command = if cfg!(windows) { "findstr ." } else { "cat" };
        let output = registry
            .get("exec")
            .unwrap()
            .invoke(
                &context(dir.path()),
                json!({"command": command, "stdin": "hello from stdin\n"}),
            )
            .await
            .unwrap();
        assert!(output.content.contains("hello from stdin"));
    }
}
