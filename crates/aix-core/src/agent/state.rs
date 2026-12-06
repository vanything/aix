use crate::message::Message;

#[derive(Debug, Default, Clone)]
pub struct AgentState {
    pub messages: Vec<Message>,
    pub steps: usize,
}
