use super::agent_event::AgentEvent;

pub trait EventSink: Send + Sync {
    fn emit(&self, event: AgentEvent);
}
