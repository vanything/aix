use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use globset::Glob;
use ignore::{WalkBuilder, WalkState};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use aix_core::primitive::{Kernel, PrimitiveError};
use aix_core::tool::typed::schema_of;
use aix_core::tool::{Tool, ToolContext, ToolError, ToolOutput};

use crate::search::{MAX_RESULTS, authorize_root};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GlobArgs {
    pub pattern: String,
    #[serde(default)]
    pub path: Option<String>,
}

pub struct GlobTool {
    kernel: Arc<Kernel>,
    parameters: Value,
}

impl GlobTool {
    pub fn new(kernel: Arc<Kernel>) -> Self {
        Self {
            kernel,
            parameters: schema_of::<GlobArgs>(),
        }
    }
}

#[async_trait]
impl Tool for GlobTool {
    fn name(&self) -> &'static str {
        "glob"
    }

    fn description(&self) -> &'static str {
        "Find files by glob pattern, honoring ignore files."
    }

    fn parameters(&self) -> &Value {
        &self.parameters
    }

    async fn invoke(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: GlobArgs = serde_json::from_value(args)
            .map_err(|error| ToolError::InvalidArguments(error.to_string()))?;
        let root = authorize_root(&self.kernel, ctx, args.path.as_deref().unwrap_or("."))?;
        let matcher = Arc::new(
            Glob::new(&args.pattern)
                .map_err(|error| ToolError::InvalidArguments(error.to_string()))?
                .compile_matcher(),
        );
        let cancel = ctx.cancel.clone();
        let cancel_check = cancel.clone();
        let root_for_walk = root.clone();
        let results = Arc::new(Mutex::new(Vec::<String>::new()));
        let results_for_walk = results.clone();

        tokio::task::spawn_blocking(move || {
            let walker = WalkBuilder::new(&root_for_walk)
                .standard_filters(true)
                .require_git(false)
                .follow_links(false)
                .build_parallel();
            walker.run(move || {
                let results = results_for_walk.clone();
                let cancel = cancel.clone();
                let matcher = matcher.clone();
                let root = root_for_walk.clone();
                Box::new(move |entry| {
                    if cancel.is_cancelled() {
                        return WalkState::Quit;
                    }
                    let Ok(entry) = entry else {
                        return WalkState::Continue;
                    };
                    if entry
                        .file_type()
                        .map(|file_type| file_type.is_dir() || file_type.is_symlink())
                        .unwrap_or(false)
                    {
                        return WalkState::Continue;
                    }
                    let path = entry.path();
                    let relative = path.strip_prefix(&root).unwrap_or(path);
                    let mut results = results.lock().unwrap();
                    if results.len() >= MAX_RESULTS {
                        return WalkState::Quit;
                    }
                    if matcher.is_match(relative) {
                        results.push(relative.to_string_lossy().to_string());
                    }
                    WalkState::Continue
                })
            });
        })
        .await
        .map_err(|error| ToolError::Failed(error.to_string()))?;

        if cancel_check.is_cancelled() {
            return Err(ToolError::Primitive(PrimitiveError::Cancelled));
        }

        let mut matches = results.lock().unwrap().clone();
        matches.sort();
        Ok(
            ToolOutput::ok(matches.join("\n")).with_metadata(serde_json::json!({
                "matches": matches.len(),
            })),
        )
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
    async fn honors_gitignore() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        std::fs::create_dir_all(dir.path().join("ignored")).unwrap();
        std::fs::write(dir.path().join("src/main.rs"), "fn main() {}").unwrap();
        std::fs::write(dir.path().join("ignored/skip.rs"), "fn skip() {}").unwrap();
        std::fs::write(dir.path().join(".gitignore"), "ignored/\n").unwrap();

        let tool = GlobTool::new(crate::test_support::workspace_kernel(dir.path()));
        let output = tool
            .invoke(
                &context(dir.path()),
                serde_json::json!({"pattern": "**/*.rs"}),
            )
            .await
            .unwrap();

        assert!(output.content.contains("main.rs"));
        assert!(!output.content.contains("skip.rs"));
    }
}
