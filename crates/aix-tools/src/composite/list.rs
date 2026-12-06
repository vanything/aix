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
pub struct ListArgs {
    pub path: String,
}

pub struct ListTool {
    kernel: Arc<Kernel>,
    parameters: Value,
}

impl ListTool {
    pub fn new(kernel: Arc<Kernel>) -> Self {
        Self {
            kernel,
            parameters: schema_of::<ListArgs>(),
        }
    }
}

#[async_trait]
impl Tool for ListTool {
    fn name(&self) -> &'static str {
        "list"
    }

    fn description(&self) -> &'static str {
        "List the entries of a directory."
    }

    fn parameters(&self) -> &Value {
        &self.parameters
    }

    async fn invoke(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: ListArgs = serde_json::from_value(args)
            .map_err(|error| ToolError::InvalidArguments(error.to_string()))?;
        let output = self
            .kernel
            .read(ReadRequest {
                path: PathBuf::from(args.path),
                offset: 0,
                limit: None,
                column: 0,
            })
            .await?;

        match output {
            ReadOutput::Directory { entries } => Ok(ToolOutput::ok(
                entries
                    .into_iter()
                    .map(|entry| entry.name)
                    .collect::<Vec<_>>()
                    .join("\n"),
            )),
            _ => Err(ToolError::Failed("list requires a directory".to_string())),
        }
    }
}
