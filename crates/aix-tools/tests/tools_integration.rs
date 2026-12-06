use aix_core::tool::ToolContext;
use aix_tools::{ToolProfile, build_registry};

#[tokio::test]
async fn standard_registry_supports_core_workflow() {
    let dir = tempfile::tempdir().unwrap();
    let registry = build_registry(ToolProfile::Standard);
    let ctx = ToolContext {
        cwd: dir.path().to_path_buf(),
        session_id: None,
    };

    let write = registry.get("write").unwrap().clone();
    write
        .invoke(
            &ctx,
            serde_json::json!({"path": "a.txt", "content": "hello world"}),
        )
        .await
        .unwrap();

    let read = registry.get("read").unwrap().clone();
    let output = read
        .invoke(&ctx, serde_json::json!({"path": "a.txt"}))
        .await
        .unwrap();
    assert_eq!(output.content, "hello world");

    let edit = registry.get("edit").unwrap().clone();
    edit.invoke(
        &ctx,
        serde_json::json!({"path": "a.txt", "old": "world", "new": "aix"}),
    )
    .await
    .unwrap();

    let output = read
        .invoke(&ctx, serde_json::json!({"path": "a.txt"}))
        .await
        .unwrap();
    assert_eq!(output.content, "hello aix");

    let list = registry.get("list").unwrap().clone();
    let output = list
        .invoke(&ctx, serde_json::json!({"path": "."}))
        .await
        .unwrap();
    assert_eq!(output.content, "a.txt");

    let glob = registry.get("glob").unwrap().clone();
    let output = glob
        .invoke(&ctx, serde_json::json!({"pattern": "*.txt"}))
        .await
        .unwrap();
    assert!(output.content.contains("a.txt"));

    let grep = registry.get("grep").unwrap().clone();
    let output = grep
        .invoke(&ctx, serde_json::json!({"pattern": "hello"}))
        .await
        .unwrap();
    assert!(output.content.contains("a.txt"));

    assert!(registry.get("exec").is_some());
}

#[tokio::test]
async fn rejects_paths_outside_the_workspace() {
    let dir = tempfile::tempdir().unwrap();
    let registry = build_registry(ToolProfile::Minimal);
    let ctx = ToolContext {
        cwd: dir.path().to_path_buf(),
        session_id: None,
    };

    let read = registry.get("read").unwrap().clone();
    let result = read
        .invoke(&ctx, serde_json::json!({"path": "../escape.txt"}))
        .await;
    assert!(result.is_err());
}
