use async_trait::async_trait;

use crate::error::SessionError;
use crate::message::Message;

use super::record::SessionEvent;

pub type SessionId = String;

#[derive(Debug, Clone)]
pub struct SessionMeta {
    pub id: SessionId,
    pub title: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Default)]
pub struct Session {
    pub meta: Option<SessionMeta>,
    pub messages: Vec<Message>,
}

#[async_trait]
pub trait SessionStore: Send + Sync {
    async fn append(&self, id: &SessionId, event: SessionEvent) -> Result<(), SessionError>;
    async fn load(&self, id: &SessionId) -> Result<Session, SessionError>;
    async fn list(&self) -> Result<Vec<SessionMeta>, SessionError>;
    async fn delete(&self, id: &SessionId) -> Result<(), SessionError>;
    async fn set_title(&self, id: &SessionId, title: &str) -> Result<(), SessionError>;
}
