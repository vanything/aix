use aix_core::error::SessionError;
use aix_core::message::Message;
use aix_core::session::{SessionEvent, SessionStore};
use aix_session::{JsonlSessionStore, SessionOptions};

#[tokio::test]
async fn persists_messages_across_store_instances() {
    let dir = tempfile::tempdir().unwrap();
    let options = SessionOptions {
        dir: Some(dir.path().to_path_buf()),
    };
    let id = "session-1".to_string();

    let first = JsonlSessionStore::new(&options);
    first
        .append(&id, SessionEvent::Message(Message::user("hello")))
        .await
        .unwrap();
    drop(first);

    let second = JsonlSessionStore::new(&options);
    let session = second.load(&id).await.unwrap();
    assert_eq!(session.messages.len(), 1);
    assert_eq!(session.messages[0].text(), "hello");

    let metas = second.list().await.unwrap();
    assert_eq!(metas.len(), 1);
    assert_eq!(metas[0].id, id);
}

#[tokio::test]
async fn missing_session_reports_not_found() {
    let dir = tempfile::tempdir().unwrap();
    let options = SessionOptions {
        dir: Some(dir.path().to_path_buf()),
    };
    let store = JsonlSessionStore::new(&options);
    let result = store.load(&"missing".to_string()).await;
    assert!(matches!(result, Err(SessionError::NotFound(_))));
}
