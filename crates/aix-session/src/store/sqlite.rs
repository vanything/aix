use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use rusqlite::{Connection, OptionalExtension, params};

use aix_core::error::SessionError;
use aix_core::message::{Message, Role};
use aix_core::session::{
    NewSession, Session, SessionMeta, SessionScope, SessionStore, project_key,
};
use aix_sqlite::{Database, DbError};

const TITLE_CHARS: usize = 60;
const SESSION_COLUMNS: &str = "id, title, directory, project, time_created, time_updated";

#[derive(Debug, Clone)]
pub struct SqliteSessionStore {
    db: Database,
}

impl SqliteSessionStore {
    pub fn new(db: Database) -> Self {
        Self { db }
    }
}

#[async_trait]
impl SessionStore for SqliteSessionStore {
    async fn create(&self, session: &NewSession) -> Result<SessionMeta, SessionError> {
        let session = session.clone();
        self.db
            .run(move |conn| create(conn, &session))
            .await
            .map_err(storage)
    }

    async fn append(&self, id: &str, messages: &[Message]) -> Result<(), SessionError> {
        let (target, messages) = (id.to_string(), messages.to_vec());
        let found = self
            .db
            .run(move |conn| append(conn, &target, &messages))
            .await
            .map_err(storage)?;
        require_found(id, found)
    }

    async fn load(&self, id: &str) -> Result<Session, SessionError> {
        let target = id.to_string();
        let loaded = self
            .db
            .run(move |conn| load(conn, &target))
            .await
            .map_err(storage)?;
        let (meta, rows) = loaded.ok_or(SessionError::NotFound(id.to_string()))?;
        let mut messages = Vec::with_capacity(rows.len());
        for row in rows {
            let message: Message = serde_json::from_str(&row)
                .map_err(|error| SessionError::Serde(error.to_string()))?;
            messages.push(message);
        }
        Ok(Session { meta, messages })
    }

    async fn list(&self, scope: SessionScope<'_>) -> Result<Vec<SessionMeta>, SessionError> {
        let project = match scope {
            SessionScope::Project(path) => Some(project_key(path)),
            SessionScope::All => None,
        };
        self.db
            .run(move |conn| list(conn, project.as_deref()))
            .await
            .map_err(storage)
    }

    async fn delete(&self, id: &str) -> Result<(), SessionError> {
        let target = id.to_string();
        let found = self
            .db
            .run(move |conn| delete(conn, &target))
            .await
            .map_err(storage)?;
        require_found(id, found)
    }

    async fn set_title(&self, id: &str, title: &str) -> Result<(), SessionError> {
        let (target, title) = (id.to_string(), title.to_string());
        let found = self
            .db
            .run(move |conn| set_title(conn, &target, &title))
            .await
            .map_err(storage)?;
        require_found(id, found)
    }
}

fn storage(error: DbError) -> SessionError {
    SessionError::Storage(error.to_string())
}

fn require_found(id: &str, found: bool) -> Result<(), SessionError> {
    if found {
        Ok(())
    } else {
        Err(SessionError::NotFound(id.to_string()))
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn create(conn: &mut Connection, session: &NewSession) -> Result<SessionMeta, DbError> {
    let now = now();
    let project = project_key(&session.project);
    let directory = session.directory.to_string_lossy().into_owned();
    conn.execute(
        "INSERT INTO session (id, project, directory, title, time_created, time_updated) \
         VALUES (?1, ?2, ?3, NULL, ?4, ?4)",
        params![session.id, project, directory, now],
    )?;
    Ok(SessionMeta {
        id: session.id.clone(),
        title: None,
        directory: session.directory.clone(),
        project: PathBuf::from(project),
        created_at: now,
        updated_at: now,
    })
}

fn append(conn: &mut Connection, id: &str, messages: &[Message]) -> Result<bool, DbError> {
    let tx = conn.transaction()?;
    let exists: Option<i64> = tx
        .query_row("SELECT 1 FROM session WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .optional()?;
    if exists.is_none() {
        return Ok(false);
    }
    let next: i64 = tx.query_row(
        "SELECT COALESCE(MAX(seq), -1) + 1 FROM message WHERE session_id = ?1",
        [id],
        |row| row.get(0),
    )?;
    let now = now();
    let mut title = None;
    {
        let mut insert = tx.prepare_cached(
            "INSERT INTO message (session_id, seq, role, data, time_created) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        for (offset, message) in messages.iter().enumerate() {
            let data = serde_json::to_string(message)
                .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
            insert.execute(params![
                id,
                next + offset as i64,
                role_name(message.role),
                data,
                now
            ])?;
        }
    }
    if next == 0
        && messages
            .first()
            .is_some_and(|message| message.role == Role::User)
    {
        title = messages.first().and_then(derive_title);
    }
    if !messages.is_empty() {
        match title {
            Some(title) => {
                tx.execute(
                    "UPDATE session SET title = ?2, time_updated = ?3 WHERE id = ?1 AND title IS NULL",
                    params![id, title, now],
                )?;
            }
            None => {
                tx.execute(
                    "UPDATE session SET time_updated = ?2 WHERE id = ?1",
                    params![id, now],
                )?;
            }
        }
    }
    tx.commit()?;
    Ok(true)
}

fn load(conn: &mut Connection, id: &str) -> Result<Option<(SessionMeta, Vec<String>)>, DbError> {
    let meta = conn
        .query_row(
            &format!("SELECT {SESSION_COLUMNS} FROM session WHERE id = ?1"),
            [id],
            meta_from_row,
        )
        .optional()?;
    let Some(meta) = meta else {
        return Ok(None);
    };
    let mut stmt = conn.prepare("SELECT data FROM message WHERE session_id = ?1 ORDER BY seq")?;
    let rows = stmt
        .query_map([id], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(Some((meta, rows)))
}

fn list(conn: &mut Connection, project: Option<&str>) -> Result<Vec<SessionMeta>, DbError> {
    let sql = match project {
        Some(_) => format!(
            "SELECT {SESSION_COLUMNS} FROM session WHERE project = ?1 \
             ORDER BY time_updated DESC, id ASC"
        ),
        None => format!("SELECT {SESSION_COLUMNS} FROM session ORDER BY time_updated DESC, id ASC"),
    };
    let mut stmt = conn.prepare(&sql)?;
    let rows: rusqlite::Result<Vec<SessionMeta>> = match project {
        Some(project) => stmt.query_map([project], meta_from_row)?.collect(),
        None => stmt.query_map([], meta_from_row)?.collect(),
    };
    Ok(rows?)
}

fn delete(conn: &mut Connection, id: &str) -> Result<bool, DbError> {
    Ok(conn.execute("DELETE FROM session WHERE id = ?1", [id])? > 0)
}

fn set_title(conn: &mut Connection, id: &str, title: &str) -> Result<bool, DbError> {
    Ok(conn.execute(
        "UPDATE session SET title = ?2 WHERE id = ?1",
        params![id, title],
    )? > 0)
}

fn meta_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SessionMeta> {
    Ok(SessionMeta {
        id: row.get(0)?,
        title: row.get(1)?,
        directory: PathBuf::from(row.get::<_, String>(2)?),
        project: PathBuf::from(row.get::<_, String>(3)?),
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

fn role_name(role: Role) -> &'static str {
    match role {
        Role::System => "system",
        Role::User => "user",
        Role::Assistant => "assistant",
        Role::Tool => "tool",
    }
}

fn derive_title(message: &Message) -> Option<String> {
    let text = message.text();
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    let title: String = line.chars().take(TITLE_CHARS).collect();
    (!title.is_empty()).then_some(title)
}
