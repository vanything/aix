use std::marker::PhantomData;
use std::sync::Arc;

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::error::ToolError;
use crate::primitive::{Action, Kernel, PrimitiveOutput, PrimitiveRequest, Resource};

use super::port::{Tool, ToolContext};
use super::types::ToolOutput;

pub fn schema_of<A: JsonSchema>() -> Value {
    let schema = schemars::schema_for!(A);
    serde_json::to_value(schema).unwrap_or(Value::Null)
}

pub type Render = fn(Action, &Resource, &PrimitiveOutput) -> ToolOutput;

pub struct Command<A> {
    pub name: &'static str,
    pub description: &'static str,
    pub action: Action,
    pub bind: fn(&ToolContext, A) -> Result<PrimitiveRequest, ToolError>,
}

pub struct CommandTool<A> {
    command: Command<A>,
    kernel: Arc<Kernel>,
    parameters: Value,
    render: Render,
    marker: PhantomData<fn(A)>,
}

impl<A> CommandTool<A>
where
    A: DeserializeOwned + JsonSchema + Send + Sync + 'static,
{
    pub fn new(command: Command<A>, kernel: Arc<Kernel>, render: Render) -> Self {
        let parameters = schema_of::<A>();
        Self {
            command,
            kernel,
            parameters,
            render,
            marker: PhantomData,
        }
    }
}

#[async_trait]
impl<A> Tool for CommandTool<A>
where
    A: DeserializeOwned + JsonSchema + Send + Sync + 'static,
{
    fn name(&self) -> &'static str {
        self.command.name
    }

    fn description(&self) -> &'static str {
        self.command.description
    }

    fn parameters(&self) -> &Value {
        &self.parameters
    }

    async fn invoke(&self, ctx: &ToolContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: A = serde_json::from_value(args)
            .map_err(|error| ToolError::InvalidArguments(error.to_string()))?;
        let request = (self.command.bind)(ctx, args)?;
        debug_assert_eq!(
            request.action(),
            self.command.action,
            "command `{}` binds action `{}` but declares `{}`",
            self.command.name,
            request.action(),
            self.command.action
        );
        let resource = request.resource();
        let output = self.kernel.invoke(request).await?;
        Ok((self.render)(self.command.action, &resource, &output))
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;
    use serde_json::json;

    use super::*;
    use crate::policy::{AllowAll, PermissionDecision, PermissionPolicy, PermissionRequest};
    use crate::primitive::{
        Capability, ExecOutput, Primitive, PrimitiveError, ReadOutput, ReadRequest,
    };

    #[derive(Debug, Deserialize, JsonSchema)]
    struct Args {
        path: String,
        #[serde(default)]
        offset: Option<usize>,
    }

    struct MockRead;

    #[async_trait]
    impl Primitive for MockRead {
        fn capability(&self) -> Capability {
            Capability::Read
        }

        async fn invoke(
            &self,
            request: PrimitiveRequest,
        ) -> Result<PrimitiveOutput, PrimitiveError> {
            match request {
                PrimitiveRequest::Read(_) => Ok(PrimitiveOutput::Read(ReadOutput::Text {
                    content: "ok".to_string(),
                    truncated: false,
                })),
                _ => Err(PrimitiveError::Failed("unexpected request".to_string())),
            }
        }
    }

    struct MockExec;

    #[async_trait]
    impl Primitive for MockExec {
        fn capability(&self) -> Capability {
            Capability::Execute
        }

        async fn invoke(
            &self,
            request: PrimitiveRequest,
        ) -> Result<PrimitiveOutput, PrimitiveError> {
            match request {
                PrimitiveRequest::Execute(_) => Ok(PrimitiveOutput::Execute(ExecOutput {
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: Some(0),
                    stdout_truncated: false,
                    stderr_truncated: false,
                })),
                _ => Err(PrimitiveError::Failed("unexpected request".to_string())),
            }
        }
    }

    struct DenyAll;

    impl PermissionPolicy for DenyAll {
        fn check(&self, _request: &PermissionRequest) -> PermissionDecision {
            PermissionDecision::Deny {
                reason: "denied".to_string(),
            }
        }
    }

    fn kernel(policy: Arc<dyn PermissionPolicy>) -> Arc<Kernel> {
        Arc::new(Kernel::new(
            Arc::new(MockRead),
            Arc::new(MockExec),
            Arc::new(MockExec),
            policy,
        ))
    }

    fn render(_action: Action, _resource: &Resource, output: &PrimitiveOutput) -> ToolOutput {
        match output {
            PrimitiveOutput::Read(ReadOutput::Text { content, .. }) => {
                ToolOutput::ok(content.clone())
            }
            _ => ToolOutput::ok("other"),
        }
    }

    fn bind(_ctx: &ToolContext, args: Args) -> Result<PrimitiveRequest, ToolError> {
        Ok(PrimitiveRequest::Read(
            ReadRequest::retrieve(args.path).window(args.offset.unwrap_or(0), None, 0),
        ))
    }

    fn tool(policy: Arc<dyn PermissionPolicy>) -> CommandTool<Args> {
        CommandTool::new(
            Command {
                name: "probe",
                description: "Probe.",
                action: Action::Retrieve,
                bind,
            },
            kernel(policy),
            render,
        )
    }

    #[test]
    fn exposes_name_description_and_schema() {
        let tool = tool(Arc::new(AllowAll));
        assert_eq!(tool.name(), "probe");
        assert_eq!(tool.description(), "Probe.");
        let parameters = tool.parameters();
        assert_eq!(parameters["type"], "object");
        assert_eq!(parameters["required"][0], "path");
        assert!(parameters["properties"]["offset"].is_object());
    }

    #[tokio::test]
    async fn binds_then_invokes_the_kernel() {
        let output = tool(Arc::new(AllowAll))
            .invoke(&ToolContext::default(), json!({"path": "a.txt"}))
            .await
            .unwrap();
        assert_eq!(output.content, "ok");
    }

    #[tokio::test]
    async fn rejects_invalid_arguments() {
        let error = tool(Arc::new(AllowAll))
            .invoke(&ToolContext::default(), json!({}))
            .await
            .unwrap_err();
        assert!(matches!(error, ToolError::InvalidArguments(_)));
    }

    #[tokio::test]
    async fn propagates_permission_denials() {
        let error = tool(Arc::new(DenyAll))
            .invoke(&ToolContext::default(), json!({"path": "a.txt"}))
            .await
            .unwrap_err();
        assert!(matches!(
            error,
            ToolError::Primitive(PrimitiveError::Denied(_))
        ));
    }

    #[tokio::test]
    #[should_panic(expected = "binds action")]
    async fn rejects_commands_that_bind_a_different_action() {
        let tool = CommandTool::new(
            Command {
                name: "bad",
                description: "Bad.",
                action: Action::Search,
                bind,
            },
            kernel(Arc::new(AllowAll)),
            render,
        );
        let _ = tool
            .invoke(&ToolContext::default(), json!({"path": "a.txt"}))
            .await;
    }
}
