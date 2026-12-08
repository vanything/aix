use std::path::{Path, PathBuf};
use std::time::Duration;

use aix_core::error::SessionError;
use aix_core::message::{Content, Message, Role, ToolCall, ToolResult};
use aix_core::session::{NewSession, SessionMeta, SessionScope, SessionStore, project_key};
use aix_session::SqliteSessionStore;
use aix_sqlite::Database;

fn open(dir: &tempfile::TempDir) -> SqliteSessionStore {
    SqliteSessionStore::new(Database::open(dir.path().join("aix.db")).unwrap())
}

fn project(dir: &tempfile::TempDir, name: &str) -> PathBuf {
    let path = dir.path().join(name);
    std::fs::create_dir_all(&path).unwrap();
    path
}

fn new_session(id: &str, directory: &Path) -> NewSession {
    NewSession {
        id: id.to_string(),
        directory: directory.to_path_buf(),
        project: directory.to_path_buf(),
    }
}

async fn settle() {
    tokio::time::sleep(Duration::from_millis(5)).await;
}

fn ids(metas: &[SessionMeta]) -> Vec<&str> {
    metas.iter().map(|meta| meta.id.as_str()).collect()
}

#[tokio::test]
async fn creates_appends_and_loads_messages_in_order() {
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir, "project");
    let store = open(&dir);

    let meta = store.create(&new_session("s1", &root)).await.unwrap();
    assert_eq!(meta.id, "s1");
    assert_eq!(meta.title, None);
    assert_eq!(meta.directory, root);
    assert!(meta.created_at > 0);
    assert_eq!(meta.updated_at, meta.created_at);

    let call = ToolCall {
        id: "c1".to_string(),
        name: "read".to_string(),
        arguments: serde_json::json!({ "path": "src/main.rs" }),
    };
    let messages = vec![
        Message::user("hello\nsecond line"),
        Message {
            role: Role::Assistant,
            content: vec![Content::text("reading"), Content::ToolCall(call.clone())],
        },
        Message {
            role: Role::Tool,
            content: vec![Content::ToolResult(ToolResult {
                call_id: "c1".to_string(),
                ok: true,
                content: "fn main() {}".to_string(),
                metadata: serde_json::Value::Null,
            })],
        },
        Message::assistant("done"),
    ];
    let mut expected = messages.clone();
    expected.push(Message::user("again"));
    store.append("s1", &messages).await.unwrap();
    store.append("s1", &[Message::user("again")]).await.unwrap();

    let session = store.load("s1").await.unwrap();
    assert_eq!(session.meta.id, "s1");
    assert_eq!(session.meta.title.as_deref(), Some("hello"));
    assert_eq!(session.messages.len(), 5);
    assert_eq!(
        serde_json::to_value(&session.messages).unwrap(),
        serde_json::to_value(&expected).unwrap()
    );
    assert!(matches!(
        &session.messages[1].content[1],
        Content::ToolCall(call) if call.id == "c1" && call.name == "read"
    ));
}

#[tokio::test]
async fn scopes_listing_by_project_and_lists_everything() {
    let dir = tempfile::tempdir().unwrap();
    let a = project(&dir, "a");
    let b = project(&dir, "b");
    let store = open(&dir);

    store.create(&new_session("a1", &a)).await.unwrap();
    settle().await;
    store.create(&new_session("a2", &a)).await.unwrap();
    settle().await;
    store.create(&new_session("b1", &b)).await.unwrap();

    let scoped = store.list(SessionScope::Project(&a)).await.unwrap();
    assert_eq!(ids(&scoped), ["a2", "a1"]);
    assert_eq!(project_key(&scoped[0].project), project_key(&a));

    let all = store.list(SessionScope::All).await.unwrap();
    assert_eq!(ids(&all), ["b1", "a2", "a1"]);

    #[cfg(windows)]
    {
        let cased = PathBuf::from(a.to_string_lossy().to_uppercase());
        let scoped = store.list(SessionScope::Project(&cased)).await.unwrap();
        assert_eq!(ids(&scoped), ["a2", "a1"]);
    }
}

#[tokio::test]
async fn orders_sessions_by_latest_activity() {
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir, "project");
    let store = open(&dir);
    store.create(&new_session("s1", &root)).await.unwrap();
    store.create(&new_session("s2", &root)).await.unwrap();

    store.append("s1", &[Message::user("first")]).await.unwrap();
    settle().await;
    store
        .append("s2", &[Message::user("second")])
        .await
        .unwrap();
    settle().await;
    store.append("s1", &[Message::user("third")]).await.unwrap();

    let metas = store.list(SessionScope::Project(&root)).await.unwrap();
    assert_eq!(ids(&metas), ["s1", "s2"]);
}

#[tokio::test]
async fn supports_titles_and_deletion() {
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir, "project");
    let store = open(&dir);
    store.create(&new_session("s1", &root)).await.unwrap();
    store
        .append("s1", &[Message::assistant("no user prompt")])
        .await
        .unwrap();
    assert_eq!(store.load("s1").await.unwrap().meta.title, None);

    store.set_title("s1", "My session").await.unwrap();
    assert_eq!(
        store.load("s1").await.unwrap().meta.title.as_deref(),
        Some("My session")
    );

    store
        .append("s1", &[Message::user("a later title must not override")])
        .await
        .unwrap();
    assert_eq!(
        store.list(SessionScope::All).await.unwrap()[0]
            .title
            .as_deref(),
        Some("My session")
    );

    store.delete("s1").await.unwrap();
    assert!(matches!(
        store.load("s1").await,
        Err(SessionError::NotFound(id)) if id == "s1"
    ));
    assert!(matches!(
        store.append("s1", &[Message::user("hello")]).await,
        Err(SessionError::NotFound(_))
    ));
    assert!(matches!(
        store.delete("s1").await,
        Err(SessionError::NotFound(_))
    ));

    store.create(&new_session("s1", &root)).await.unwrap();
    assert!(store.load("s1").await.unwrap().messages.is_empty());
}

#[tokio::test]
async fn missing_session_reports_not_found() {
    let dir = tempfile::tempdir().unwrap();
    let store = open(&dir);

    assert!(matches!(
        store.load("missing").await,
        Err(SessionError::NotFound(_))
    ));
    assert!(matches!(
        store.append("missing", &[Message::user("hello")]).await,
        Err(SessionError::NotFound(_))
    ));
    assert!(matches!(
        store.set_title("missing", "title").await,
        Err(SessionError::NotFound(_))
    ));
    assert!(matches!(
        store.delete("missing").await,
        Err(SessionError::NotFound(_))
    ));
}

#[tokio::test]
async fn persists_across_store_instances() {
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir, "project");
    let id = "session-1".to_string();

    let first = open(&dir);
    first.create(&new_session(&id, &root)).await.unwrap();
    first.append(&id, &[Message::user("hello")]).await.unwrap();
    drop(first);

    let second = open(&dir);
    let session = second.load(&id).await.unwrap();
    assert_eq!(session.messages.len(), 1);
    assert_eq!(session.messages[0].text(), "hello");
    assert_eq!(
        ids(&second.list(SessionScope::All).await.unwrap()),
        ["session-1"]
    );
}

#[tokio::test]
async fn rejects_duplicate_ids() {
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir, "project");
    let store = open(&dir);
    store.create(&new_session("s1", &root)).await.unwrap();

    assert!(matches!(
        store.create(&new_session("s1", &root)).await,
        Err(SessionError::Storage(_))
    ));
}
