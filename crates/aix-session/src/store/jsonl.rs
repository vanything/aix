use std::path::PathBuf;

use async_trait::async_trait;
use tokio::io::AsyncWriteExt;

use aix_core::error::SessionError;
use aix_core::session::{Session, SessionEvent, SessionId, SessionMeta, SessionStore};

use crate::SessionOptions;

#[derive(Debug, Clone)]
pub struct JsonlSessionStore {
    dir: PathBuf,
}

impl JsonlSessionStore {
    pub fn new(options: &SessionOptions) -> Self {
        let dir = options
            .dir
            .clone()
            .unwrap_or_else(|| std::env::temp_dir().join("aix-sessions"));
        Self { dir }
    }

    fn path(&self, id: &SessionId) -> PathBuf {
        self.dir.join(format!("{id}.jsonl"))
    }
}

#[async_trait]
impl SessionStore for JsonlSessionStore {
    async fn append(&self, id: &SessionId, event: SessionEvent) -> Result<(), SessionError> {
        tokio::fs::create_dir_all(&self.dir).await?;
        let line = serde_json::to_string(&event)
            .map_err(|error| SessionError::Serde(error.to_string()))?;
        let mut file = tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.path(id))
            .await?;
        file.write_all(line.as_bytes()).await?;
        file.write_all(b"\n").await?;
        Ok(())
    }

    async fn load(&self, id: &SessionId) -> Result<Session, SessionError> {
        let text = tokio::fs::read_to_string(self.path(id)).await?;
        let mut messages = Vec::new();
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            let event: SessionEvent = serde_json::from_str(line)
                .map_err(|error| SessionError::Serde(error.to_string()))?;
            if let SessionEvent::Message(message) = event {
                messages.push(message);
            }
        }
        Ok(Session {
            meta: Some(SessionMeta {
                id: id.clone(),
                title: None,
                created_at: 0,
            }),
            messages,
        })
    }

    async fn list(&self) -> Result<Vec<SessionMeta>, SessionError> {
        tokio::fs::create_dir_all(&self.dir).await?;
        let mut entries = tokio::fs::read_dir(&self.dir).await?;
        let mut metas = Vec::new();
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.extension().and_then(|extension| extension.to_str()) == Some("jsonl")
                && let Some(id) = path.file_stem().and_then(|stem| stem.to_str())
            {
                metas.push(SessionMeta {
                    id: id.to_string(),
                    title: None,
                    created_at: 0,
                });
            }
        }
        Ok(metas)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use aix_core::message::Message;

    #[tokio::test]
    async fn appends_loads_and_lists_sessions() {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonlSessionStore::new(&SessionOptions {
            dir: Some(dir.path().to_path_buf()),
        });
        let id = "session-1".to_string();

        store
            .append(&id, SessionEvent::Message(Message::user("hello")))
            .await
            .unwrap();
        store
            .append(&id, SessionEvent::Message(Message::assistant("hi")))
            .await
            .unwrap();

        let session = store.load(&id).await.unwrap();
        assert_eq!(session.messages.len(), 2);
        assert_eq!(session.messages[0].text(), "hello");
        assert_eq!(session.messages[1].text(), "hi");

        let metas = store.list().await.unwrap();
        assert!(metas.iter().any(|meta| meta.id == id));
    }
}
