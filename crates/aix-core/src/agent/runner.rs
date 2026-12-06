use std::sync::Arc;

use futures_util::StreamExt;

use crate::context::{Budget, ContextStrategy};
use crate::error::AgentError;
use crate::event::{AgentEvent, EventSink};
use crate::message::{Content, Message, Role, ToolCall, ToolResult};
use crate::policy::{PermissionDecision, PermissionPolicy, PermissionRequest};
use crate::provider::{ChatRequest, Provider, StreamEvent, ToolSpec};
use crate::tool::{ToolContext, ToolOutput, ToolRegistry};

use super::state::AgentState;

pub struct AgentLoop {
    pub provider: Arc<dyn Provider>,
    pub tools: Arc<ToolRegistry>,
    pub policy: Arc<dyn PermissionPolicy>,
    pub events: Arc<dyn EventSink>,
    pub context: Arc<dyn ContextStrategy>,
    pub model: String,
    pub max_steps: usize,
}

impl AgentLoop {
    pub async fn run(&self, state: &mut AgentState) -> Result<Message, AgentError> {
        for _ in 0..self.max_steps {
            state.steps += 1;
            tracing::debug!(step = state.steps, "agent turn started");
            self.events.emit(AgentEvent::TurnStarted);

            let tools = self
                .tools
                .iter()
                .map(|(_, tool)| ToolSpec {
                    name: tool.name().to_string(),
                    description: tool.description().to_string(),
                    parameters: tool.parameters().clone(),
                })
                .collect();

            let request = ChatRequest {
                model: self.model.clone(),
                messages: self.context.build(&state.messages, Budget::default()),
                tools,
            };

            let mut stream = self.provider.stream(request).await?;
            let mut text = String::new();
            let mut calls: Vec<ToolCall> = Vec::new();

            while let Some(item) = stream.next().await {
                match item? {
                    StreamEvent::TextDelta { text: delta } => {
                        self.events.emit(AgentEvent::TextDelta {
                            text: delta.clone(),
                        });
                        text.push_str(&delta);
                    }
                    StreamEvent::ToolCall {
                        id,
                        name,
                        arguments,
                    } => {
                        calls.push(ToolCall {
                            id,
                            name,
                            arguments,
                        });
                    }
                    StreamEvent::Done => {}
                }
            }

            let mut content = Vec::new();
            if !text.is_empty() {
                content.push(Content::text(text));
            }
            for call in &calls {
                content.push(Content::ToolCall(call.clone()));
            }

            let assistant = Message {
                role: Role::Assistant,
                content,
            };
            state.messages.push(assistant.clone());

            if calls.is_empty() {
                self.events.emit(AgentEvent::TurnFinished);
                return Ok(assistant);
            }

            for call in calls {
                self.events.emit(AgentEvent::ToolCallStarted(call.clone()));
                let decision = self.policy.check(&PermissionRequest {
                    tool: call.name.clone(),
                    summary: call.name.clone(),
                });

                let output = match decision {
                    PermissionDecision::Allow => match self.tools.get(&call.name) {
                        Some(tool) => {
                            match tool
                                .invoke(&self.tool_context(), call.arguments.clone())
                                .await
                            {
                                Ok(output) => output,
                                Err(error) => ToolOutput::error(error.to_string()),
                            }
                        }
                        None => ToolOutput::error(format!("tool not found: {}", call.name)),
                    },
                    PermissionDecision::Deny { reason } => ToolOutput::error(reason),
                };

                self.events.emit(AgentEvent::ToolCallFinished {
                    call_id: call.id.clone(),
                    ok: !output.is_error,
                });

                state.messages.push(Message {
                    role: Role::Tool,
                    content: vec![Content::ToolResult(ToolResult {
                        call_id: call.id,
                        ok: !output.is_error,
                        content: output.content,
                    })],
                });
            }
        }

        Err(AgentError::MaxStepsExceeded)
    }

    fn tool_context(&self) -> ToolContext {
        ToolContext {
            cwd: std::env::current_dir().unwrap_or_default(),
            session_id: None,
        }
    }
}
