use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use globset::Glob;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use aix_core::primitive::{Kernel, PrimitiveError, ReadOutput, ReadRequest};
use aix_core::tool::typed::schema_of;
use aix_core::tool::{Tool, ToolContext, ToolError, ToolOutput};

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
        "Find files by glob pattern."
    }

    fn parameters(&self) -> &Value {
        &self.parameters
    }

    async fn invoke(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: GlobArgs = serde_json::from_value(args)
            .map_err(|error| ToolError::InvalidArguments(error.to_string()))?;
        let matcher = Glob::new(&args.pattern)
            .map_err(|error| ToolError::InvalidArguments(error.to_string()))?
            .compile_matcher();
        let base = PathBuf::from(args.path.as_deref().unwrap_or("."));

        let mut matches = Vec::new();
        let mut stack = vec![base.clone()];

        while let Some(dir) = stack.pop() {
            if ctx.cancel.is_cancelled() {
                return Err(ToolError::Primitive(PrimitiveError::Cancelled));
            }
            let output = self
                .kernel
                .read(ReadRequest {
                    path: dir.clone(),
                    offset: 0,
                    limit: None,
                    column: 0,
                })
                .await?;
            if let ReadOutput::Directory { entries } = output {
                for entry in entries {
                    let path = dir.join(&entry.name);
                    let relative = path.strip_prefix(&base).unwrap_or(&path);
                    if matcher.is_match(relative) {
                        matches.push(relative.to_string_lossy().to_string());
                    }
                    if entry.is_dir {
                        stack.push(path);
                    }
                }
            }
        }

        matches.sort();
        Ok(ToolOutput::ok(matches.join("\n")))
    }
}
