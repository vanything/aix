use std::path::Path;

use async_trait::async_trait;
use globset::{Glob, GlobMatcher};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use aix_core::tool::typed::schema_of;
use aix_core::tool::{Tool, ToolContext, ToolError, ToolOutput};

use crate::path::resolve_within;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GlobArgs {
    pub pattern: String,
    #[serde(default)]
    pub path: Option<String>,
}

pub struct GlobTool {
    parameters: Value,
}

impl GlobTool {
    pub fn new() -> Self {
        Self {
            parameters: schema_of::<GlobArgs>(),
        }
    }
}

impl Default for GlobTool {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Tool for GlobTool {
    fn name(&self) -> &'static str {
        "glob"
    }

    fn description(&self) -> &'static str {
        "Find files by glob pattern."
    }

    fn parameters(&self) -> &Value {
        &self.parameters
    }

    async fn invoke(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: GlobArgs = serde_json::from_value(args)
            .map_err(|error| ToolError::InvalidArguments(error.to_string()))?;
        let root = resolve_within(&ctx.cwd, args.path.as_deref().unwrap_or("."))?;
        let matcher = Glob::new(&args.pattern)
            .map_err(|error| ToolError::InvalidArguments(error.to_string()))?
            .compile_matcher();
        let mut matches = Vec::new();
        walk(&root, &root, &matcher, &mut matches);
        matches.sort();
        Ok(ToolOutput::ok(matches.join("\n")))
    }
}

fn walk(root: &Path, dir: &Path, matcher: &GlobMatcher, output: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let relative = path.strip_prefix(root).unwrap_or(&path);
        if matcher.is_match(relative) {
            output.push(relative.to_string_lossy().to_string());
        }
        if path.is_dir() {
            walk(root, &path, matcher, output);
        }
    }
}
