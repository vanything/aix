use std::marker::PhantomData;

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::error::ToolError;

use super::port::{Tool, ToolContext};
use super::types::ToolOutput;

pub fn schema_of<A: JsonSchema>() -> Value {
    let schema = schemars::schema_for!(A);
    serde_json::to_value(schema).unwrap_or(Value::Null)
}

pub struct TypedTool<A, F> {
    name: &'static str,
    description: &'static str,
    parameters: Value,
    func: F,
    marker: PhantomData<fn(A) -> A>,
}

impl<A, F> TypedTool<A, F>
where
    A: JsonSchema,
{
    pub fn new(name: &'static str, description: &'static str, func: F) -> Self {
        Self {
            name,
            description,
            parameters: schema_of::<A>(),
            func,
            marker: PhantomData,
        }
    }
}

#[async_trait]
impl<A, F, Fut> Tool for TypedTool<A, F>
where
    A: DeserializeOwned + JsonSchema + Send + 'static,
    F: Fn(A) -> Fut + Send + Sync,
    Fut: std::future::Future<Output = Result<ToolOutput, ToolError>> + Send,
{
    fn name(&self) -> &'static str {
        self.name
    }

    fn description(&self) -> &'static str {
        self.description
    }

    fn parameters(&self) -> &Value {
        &self.parameters
    }

    async fn invoke(&self, _ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args = serde_json::from_value(args)
            .map_err(|error| ToolError::InvalidArguments(error.to_string()))?;
        (self.func)(args).await
    }
}
