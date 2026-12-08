use aix_core::message::Content;
use aix_core::session::{Session, SessionMeta, project_key};

use super::clock::utc;

pub fn row(meta: &SessionMeta, show_directory: bool) -> String {
    let mut line = format!(
        "{}\t{}\t{}",
        meta.id,
        meta.title.as_deref().unwrap_or("(untitled)"),
        utc(meta.updated_at)
    );
    if show_directory {
        line.push('\t');
        line.push_str(&meta.directory.display().to_string());
    }
    line
}

pub fn transcript(session: &Session) -> String {
    let meta = &session.meta;
    let mut out = format!(
        "session: {}\ntitle: {}\ndirectory: {}\n",
        meta.id,
        meta.title.as_deref().unwrap_or("(untitled)"),
        meta.directory.display()
    );
    if project_key(&meta.project) != project_key(&meta.directory) {
        out.push_str(&format!("project: {}\n", meta.project.display()));
    }
    out.push_str(&format!(
        "created: {}\nupdated: {}\n",
        utc(meta.created_at),
        utc(meta.updated_at)
    ));
    for message in &session.messages {
        for content in &message.content {
            out.push_str(&format!("{}: ", message.role));
            out.push_str(&content_line(content));
            out.push('\n');
        }
    }
    out
}

fn content_line(content: &Content) -> String {
    match content {
        Content::Text { text } => text.clone(),
        Content::ToolCall(call) => format!("[tool call] {} {}", call.name, call.id),
        Content::ToolResult(result) => format!(
            "[tool result] {} ok={} ({} chars)",
            result.call_id,
            result.ok,
            result.content.chars().count()
        ),
        _ => "[unsupported content]".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use aix_core::message::{Message, Role, ToolCall, ToolResult};

    #[test]
    fn rows_show_the_title_fallback_and_optional_directory() {
        let meta = SessionMeta {
            id: "s1".to_string(),
            title: None,
            directory: std::path::PathBuf::from("/repo"),
            project: std::path::PathBuf::from("/repo"),
            created_at: 0,
            updated_at: 1_796_748_000_000,
        };
        assert_eq!(row(&meta, false), "s1\t(untitled)\t2026-12-08T16:40:00Z");

        let titled = SessionMeta {
            title: Some("My session".to_string()),
            ..meta.clone()
        };
        assert_eq!(
            row(&titled, true),
            "s1\tMy session\t2026-12-08T16:40:00Z\t/repo"
        );
    }

    #[test]
    fn transcripts_render_every_message_and_tool_activity() {
        let session = Session {
            meta: SessionMeta::default(),
            messages: vec![
                Message::user("hello"),
                Message {
                    role: Role::Assistant,
                    content: vec![
                        Content::text("reading"),
                        Content::ToolCall(ToolCall {
                            id: "c1".to_string(),
                            name: "read".to_string(),
                            arguments: serde_json::Value::Null,
                        }),
                    ],
                },
                Message {
                    role: Role::Tool,
                    content: vec![Content::ToolResult(ToolResult {
                        call_id: "c1".to_string(),
                        ok: true,
                        content: "fn main() {}".to_string(),
                        ..Default::default()
                    })],
                },
            ],
        };

        let text = transcript(&session);
        assert!(text.starts_with("session: \n"));
        assert!(!text.contains("project: "));
        assert!(text.contains("user: hello\n"));
        assert!(text.contains("assistant: reading\n"));
        assert!(text.contains("assistant: [tool call] read c1\n"));
        assert!(text.contains("tool: [tool result] c1 ok=true (12 chars)\n"));
    }

    #[test]
    fn transcripts_show_the_project_when_it_differs_from_the_directory() {
        let session = Session {
            meta: SessionMeta {
                directory: std::path::PathBuf::from("/repo/crates"),
                project: std::path::PathBuf::from("/repo"),
                ..SessionMeta::default()
            },
            messages: Vec::new(),
        };

        let text = transcript(&session);
        assert!(text.contains("directory: /repo/crates\nproject: /repo\n"));
    }
}
