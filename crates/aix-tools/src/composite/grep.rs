use std::path::Path;

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use aix_core::tool::typed::schema_of;
use aix_core::tool::{Tool, ToolContext, ToolError, ToolOutput};

use crate::path::resolve_within;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GrepArgs {
    pub pattern: String,
    #[serde(default)]
    pub path: Option<String>,
}

pub struct GrepTool {
    parameters: Value,
}

impl GrepTool {
    pub fn new() -> Self {
        Self {
            parameters: schema_of::<GrepArgs>(),
        }
    }
}

impl Default for GrepTool {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Tool for GrepTool {
    fn name(&self) -> &'static str {
        "grep"
    }

    fn description(&self) -> &'static str {
        "Search files for a substring."
    }

    fn parameters(&self) -> &Value {
        &self.parameters
    }

    async fn invoke(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: GrepArgs = serde_json::from_value(args)
            .map_err(|error| ToolError::InvalidArguments(error.to_string()))?;
        let root = resolve_within(&ctx.cwd, args.path.as_deref().unwrap_or("."))?;
        let mut matches = Vec::new();
        search(&root, &root, &args.pattern, &mut matches);
        matches.sort();
        Ok(ToolOutput::ok(matches.join("\n")))
    }
}

fn search(root: &Path, dir: &Path, pattern: &str, output: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            search(root, &path, pattern, output);
            continue;
        }
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        let relative = path.strip_prefix(root).unwrap_or(&path);
        for (index, line) in content.lines().enumerate() {
            if line.contains(pattern) {
                output.push(format!("{}:{}: {}", relative.display(), index + 1, line));
            }
        }
    }
}
