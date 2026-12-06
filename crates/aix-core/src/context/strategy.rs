use crate::message::Message;

use super::budget::Budget;

pub trait ContextStrategy: Send + Sync {
    fn build(&self, history: &[Message], budget: Budget) -> Vec<Message>;
}
