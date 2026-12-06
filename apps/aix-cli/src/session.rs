use std::time::{SystemTime, UNIX_EPOCH};

use aix_core::agent::AgentState;
use aix_core::message::Message;
use aix_core::session::{SessionEvent, SessionStore};

pub fn new_id() -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    format!("{millis}-{}", std::process::id())
}

pub async fn load_state(store: &dyn SessionStore, id: Option<&str>) -> anyhow::Result<AgentState> {
    match id {
        Some(id) => {
            let session = store.load(&id.to_string()).await?;
            Ok(AgentState {
                messages: session.messages,
                steps: 0,
            })
        }
        None => Ok(AgentState::default()),
    }
}

pub async fn append_messages(
    store: &dyn SessionStore,
    id: &str,
    messages: &[Message],
) -> anyhow::Result<()> {
    for message in messages {
        store
            .append(&id.to_string(), SessionEvent::Message(message.clone()))
            .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    use aix_session::{JsonlSessionStore, SessionOptions};

    #[tokio::test]
    async fn persists_and_loads_messages() {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonlSessionStore::new(&SessionOptions {
            dir: Some(dir.path().to_path_buf()),
        });
        let id = "test-session";

        let mut state = AgentState::default();
        state.messages.push(Message::user("hello"));
        append_messages(&store, id, &state.messages).await.unwrap();

        let loaded = load_state(&store, Some(id)).await.unwrap();
        assert_eq!(loaded.messages.len(), 1);
        assert_eq!(loaded.messages[0].text(), "hello");
    }

    #[test]
    fn session_ids_are_non_empty() {
        assert!(!new_id().is_empty());
    }
}
