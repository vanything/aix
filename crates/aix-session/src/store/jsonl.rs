use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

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
        let dir = options.dir.clone().unwrap_or_else(|| {
            std::env::current_dir()
                .unwrap_or_default()
                .join(".aix/sessions")
        });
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
        let path = self.path(id);
        let text = match tokio::fs::read_to_string(&path).await {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(SessionError::NotFound(id.clone()));
            }
            Err(error) => return Err(SessionError::Io(error)),
        };
        let mut messages = Vec::new();
        let mut title = None;
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            let event: SessionEvent = serde_json::from_str(line)
                .map_err(|error| SessionError::Serde(error.to_string()))?;
            match event {
                SessionEvent::Message(message) => messages.push(message),
                SessionEvent::Title { title: value } => title = Some(value),
                _ => {}
            }
        }
        Ok(Session {
            meta: Some(SessionMeta {
                id: id.clone(),
                title,
                created_at: created_at(&path).await,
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
                    title: read_title(&path).await,
                    created_at: created_at(&path).await,
                });
            }
        }
        Ok(metas)
    }

    async fn delete(&self, id: &SessionId) -> Result<(), SessionError> {
        match tokio::fs::remove_file(self.path(id)).await {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Err(SessionError::NotFound(id.clone()))
            }
            Err(error) => Err(SessionError::Io(error)),
        }
    }

    async fn set_title(&self, id: &SessionId, title: &str) -> Result<(), SessionError> {
        self.append(
            id,
            SessionEvent::Title {
                title: title.to_string(),
            },
        )
        .await
    }
}

async fn read_title(path: &Path) -> Option<String> {
    let text = tokio::fs::read_to_string(path).await.ok()?;
    let mut title = None;
    for line in text.lines() {
        if let Ok(SessionEvent::Title { title: value }) = serde_json::from_str::<SessionEvent>(line)
        {
            title = Some(value);
        }
    }
    title
}

async fn created_at(path: &Path) -> i64 {
    tokio::fs::metadata(path)
        .await
        .ok()
        .and_then(|metadata| metadata.created().or_else(|_| metadata.modified()).ok())
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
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

    #[tokio::test]
    async fn supports_titles_and_deletion() {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonlSessionStore::new(&SessionOptions {
            dir: Some(dir.path().to_path_buf()),
        });
        let id = "session-2".to_string();

        store
            .append(&id, SessionEvent::Message(Message::user("hello")))
            .await
            .unwrap();
        store.set_title(&id, "My session").await.unwrap();

        let session = store.load(&id).await.unwrap();
        assert_eq!(
            session.meta.as_ref().unwrap().title.as_deref(),
            Some("My session")
        );

        let metas = store.list().await.unwrap();
        assert!(
            metas
                .iter()
                .any(|meta| { meta.id == id && meta.title.as_deref() == Some("My session") })
        );

        store.delete(&id).await.unwrap();
        assert!(matches!(
            store.load(&id).await,
            Err(SessionError::NotFound(_))
        ));
    }
}
