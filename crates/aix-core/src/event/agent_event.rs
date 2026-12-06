use crate::message::ToolCall;

#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum AgentEvent {
    TurnStarted,
    TextDelta { text: String },
    ToolCallStarted(ToolCall),
    ToolCallFinished { call_id: String, ok: bool },
    TurnFinished,
}
