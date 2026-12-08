use std::path::{Path, PathBuf};

use async_trait::async_trait;

use crate::error::SessionError;
use crate::message::Message;

pub type SessionId = String;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSession {
    pub id: SessionId,
    pub directory: PathBuf,
    pub project: PathBuf,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionMeta {
    pub id: SessionId,
    pub title: Option<String>,
    pub directory: PathBuf,
    pub project: PathBuf,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Default)]
pub struct Session {
    pub meta: SessionMeta,
    pub messages: Vec<Message>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionScope<'a> {
    Project(&'a Path),
    All,
}

#[async_trait]
pub trait SessionStore: Send + Sync {
    async fn create(&self, session: &NewSession) -> Result<SessionMeta, SessionError>;
    async fn append(&self, id: &str, messages: &[Message]) -> Result<(), SessionError>;
    async fn load(&self, id: &str) -> Result<Session, SessionError>;
    async fn list(&self, scope: SessionScope<'_>) -> Result<Vec<SessionMeta>, SessionError>;
    async fn delete(&self, id: &str) -> Result<(), SessionError>;
    async fn set_title(&self, id: &str, title: &str) -> Result<(), SessionError>;
}
