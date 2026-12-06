use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use aix_core::primitive::{Kernel, PrimitiveError, ReadOutput, ReadRequest};
use aix_core::tool::typed::schema_of;
use aix_core::tool::{Tool, ToolContext, ToolError, ToolOutput};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GrepArgs {
    pub pattern: String,
    #[serde(default)]
    pub path: Option<String>,
}

pub struct GrepTool {
    kernel: Arc<Kernel>,
    parameters: Value,
}

impl GrepTool {
    pub fn new(kernel: Arc<Kernel>) -> Self {
        Self {
            kernel,
            parameters: schema_of::<GrepArgs>(),
        }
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
        let base = PathBuf::from(args.path.as_deref().unwrap_or("."));

        let mut matches = Vec::new();
        let mut stack = vec![base.clone()];

        while let Some(path) = stack.pop() {
            if ctx.cancel.is_cancelled() {
                return Err(ToolError::Primitive(PrimitiveError::Cancelled));
            }
            let output = self
                .kernel
                .read(ReadRequest {
                    path: path.clone(),
                    offset: 0,
                    limit: None,
                    column: 0,
                })
                .await?;
            match output {
                ReadOutput::Directory { entries } => {
                    for entry in entries {
                        stack.push(path.join(entry.name));
                    }
                }
                ReadOutput::Text { content, .. } => {
                    let relative = path.strip_prefix(&base).unwrap_or(&path);
                    for (index, line) in content.lines().enumerate() {
                        if line.contains(&args.pattern) {
                            matches.push(format!("{}:{}: {}", relative.display(), index + 1, line));
                        }
                    }
                }
                _ => {}
            }
        }

        matches.sort();
        Ok(ToolOutput::ok(matches.join("\n")))
    }
}
