use crate::message::{Content, Message, Role};

use super::budget::Budget;
use super::strategy::ContextStrategy;

const SUMMARY_TOKENS: usize = 64;

#[derive(Debug, Default, Clone, Copy)]
pub struct ContextBuilder;

impl ContextStrategy for ContextBuilder {
    fn build(&self, history: &[Message], budget: Budget) -> Vec<Message> {
        let keep_from = recent_start(history, budget.max_tokens);
        if keep_from == 0 {
            return history.to_vec();
        }

        if budget.max_tokens <= SUMMARY_TOKENS {
            return history[keep_from..].to_vec();
        }

        let summary_from = recent_start(history, budget.max_tokens - SUMMARY_TOKENS);
        let summary = summarize(&history[..summary_from]);
        let mut result = Vec::with_capacity(history.len() - summary_from + 1);
        result.push(Message::system(summary));
        result.extend_from_slice(&history[summary_from..]);
        result
    }
}

fn recent_start(history: &[Message], max_tokens: usize) -> usize {
    let mut used_tokens = 0usize;
    let mut keep_from = history.len();

    for (index, message) in history.iter().enumerate().rev() {
        let tokens = estimate_tokens(message);
        if keep_from < history.len() && used_tokens + tokens > max_tokens {
            break;
        }
        used_tokens += tokens;
        keep_from = index;
    }

    keep_from
}

fn estimate_tokens(message: &Message) -> usize {
    let chars: usize = message
        .content
        .iter()
        .map(|content| match content {
            Content::Text { text } => text.chars().count(),
            Content::ToolCall(call) => {
                call.name.chars().count() + call.arguments.to_string().chars().count()
            }
            Content::ToolResult(result) => result.content.chars().count(),
        })
        .sum();
    chars.div_ceil(4)
}

fn summarize(omitted: &[Message]) -> String {
    let mut summary = format!(
        "[context summary] {} earlier messages omitted.",
        omitted.len()
    );
    if let Some(first) = omitted.iter().find(|message| message.role == Role::User) {
        let request: String = first.text().chars().take(200).collect();
        if !request.is_empty() {
            summary.push_str(" Initial request: ");
            summary.push_str(&request);
        }
    }
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_recent_messages_within_the_token_budget() {
        let history: Vec<Message> = (0..5)
            .map(|index| Message::user(index.to_string()))
            .collect();
        let result = ContextBuilder.build(&history, Budget { max_tokens: 2 });
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].text(), "3");
        assert_eq!(result[1].text(), "4");
    }

    #[test]
    fn counts_tool_results_toward_the_budget() {
        use crate::message::ToolResult;

        let history = vec![
            Message {
                role: Role::Tool,
                content: vec![Content::ToolResult(ToolResult {
                    call_id: "call-1".to_string(),
                    ok: true,
                    content: "x".repeat(40),
                    metadata: Default::default(),
                })],
            },
            Message::user("new"),
        ];
        let result = ContextBuilder.build(&history, Budget { max_tokens: 2 });
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].text(), "new");
    }

    #[test]
    fn compacts_older_messages_into_a_summary() {
        let mut history = vec![Message::user("initial task")];
        for index in 0..60 {
            history.push(Message::user(format!("step {index}")));
        }

        let result = ContextBuilder.build(&history, Budget { max_tokens: 100 });

        assert_eq!(result[0].role, Role::System);
        assert!(result[0].text().contains("earlier messages omitted"));
        assert!(result[0].text().contains("initial task"));
        assert!(result.len() < history.len());
    }
}
