use std::sync::Arc;

use futures_util::StreamExt;

use crate::cancel::CancelToken;
use crate::context::{Budget, ContextStrategy};
use crate::error::AgentError;
use crate::event::{AgentEvent, EventSink};
use crate::message::{Content, Message, Role, ToolCall, ToolResult};
use crate::provider::{ChatRequest, Provider, StreamEvent, ToolSpec};
use crate::tool::{ToolContext, ToolOutput, ToolRegistry};

use super::state::AgentState;

pub struct AgentLoop {
    pub provider: Arc<dyn Provider>,
    pub tools: Arc<ToolRegistry>,
    pub events: Arc<dyn EventSink>,
    pub context: Arc<dyn ContextStrategy>,
    pub model: String,
    pub max_steps: usize,
    pub budget: Budget,
    pub cancel: CancelToken,
    pub system_prompt: Option<String>,
}

impl AgentLoop {
    pub async fn run(&self, state: &mut AgentState) -> Result<Message, AgentError> {
        for _ in 0..self.max_steps {
            if self.cancel.is_cancelled() {
                return Err(AgentError::Cancelled);
            }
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

            let system_tokens = self
                .system_prompt
                .as_ref()
                .map(|prompt| prompt.chars().count().div_ceil(4))
                .unwrap_or(0);
            let budget = Budget {
                max_tokens: self.budget.max_tokens.saturating_sub(system_tokens),
            };
            let mut messages = Vec::new();
            if let Some(prompt) = &self.system_prompt {
                messages.push(Message::system(prompt.clone()));
            }
            messages.extend(self.context.build(&state.messages, budget));

            let request = ChatRequest {
                model: self.model.clone(),
                messages,
                tools,
            };

            let mut stream = tokio::select! {
                _ = self.cancel.cancelled() => return Err(AgentError::Cancelled),
                result = self.provider.stream(request) => result?,
            };
            let mut text = String::new();
            let mut calls: Vec<ToolCall> = Vec::new();

            loop {
                let item = tokio::select! {
                    _ = self.cancel.cancelled() => return Err(AgentError::Cancelled),
                    item = stream.next() => item,
                };
                let Some(item) = item else {
                    break;
                };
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
                if self.cancel.is_cancelled() {
                    return Err(AgentError::Cancelled);
                }
                self.events.emit(AgentEvent::ToolCallStarted(call.clone()));

                let output = match self.tools.get(&call.name) {
                    Some(tool) => {
                        match tool
                            .invoke(&self.tool_context(), call.arguments.clone())
                            .await
                        {
                            Ok(output) => output,
                            Err(error) => ToolOutput::error(error.to_string()),
                        }
                    }
                    None => {
                        let available = self
                            .tools
                            .iter()
                            .map(|(name, _)| name.as_str())
                            .collect::<Vec<_>>()
                            .join(", ");
                        ToolOutput::error(format!(
                            "tool not found: {}; available tools: {}",
                            call.name, available
                        ))
                    }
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
                        metadata: output.metadata,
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
            cancel: self.cancel.clone(),
        }
    }
}
