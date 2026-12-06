use crate::message::{Content, Message};

use super::budget::Budget;
use super::strategy::ContextStrategy;

#[derive(Debug, Default, Clone, Copy)]
pub struct ContextBuilder;

impl ContextStrategy for ContextBuilder {
    fn build(&self, history: &[Message], budget: Budget) -> Vec<Message> {
        let start = history.len().saturating_sub(budget.max_messages);
        let recent = &history[start..];
        let mut used = 0usize;
        let mut keep_from = recent.len();

        for (index, message) in recent.iter().enumerate().rev() {
            let size: usize = message
                .content
                .iter()
                .map(|content| match content {
                    Content::Text { text } => text.chars().count(),
                    _ => 0,
                })
                .sum();
            if keep_from < recent.len() && used + size > budget.max_chars {
                break;
            }
            used += size;
            keep_from = index;
        }

        recent[keep_from..].to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_most_recent_messages() {
        let history: Vec<Message> = (0..5)
            .map(|index| Message::user(index.to_string()))
            .collect();
        let result = ContextBuilder.build(
            &history,
            Budget {
                max_messages: 2,
                max_chars: 100,
            },
        );
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].text(), "3");
        assert_eq!(result[1].text(), "4");
    }

    #[test]
    fn trims_by_character_budget() {
        let history = vec![Message::user("aaaa"), Message::user("bbbb")];
        let result = ContextBuilder.build(
            &history,
            Budget {
                max_messages: 10,
                max_chars: 4,
            },
        );
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].text(), "bbbb");
    }
}
