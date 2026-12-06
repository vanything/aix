use crate::message::Message;

use super::budget::Budget;
use super::strategy::ContextStrategy;

#[derive(Debug, Default, Clone, Copy)]
pub struct ContextBuilder;

impl ContextStrategy for ContextBuilder {
    fn build(&self, history: &[Message], budget: Budget) -> Vec<Message> {
        let start = history.len().saturating_sub(budget.max_messages);
        history[start..].to_vec()
    }
}
