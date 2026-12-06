use std::sync::Arc;

use aix_core::policy::AllowAll;
use aix_core::primitive::Kernel;
use aix_core::tool::ToolContext;
use aix_primitives::{OsExec, OsRead, OsWrite};
use aix_tools::{ToolProfile, build_registry};

fn kernel(root: &std::path::Path) -> Arc<Kernel> {
    Arc::new(Kernel::new(
        Arc::new(OsRead::new(root.to_path_buf())),
        Arc::new(OsWrite::new(root.to_path_buf())),
        Arc::new(OsExec::new(root.to_path_buf())),
        Arc::new(AllowAll),
    ))
}

#[tokio::test]
async fn standard_registry_supports_core_workflow() {
    let dir = tempfile::tempdir().unwrap();
    let registry = build_registry(ToolProfile::Standard, kernel(dir.path()));
    let ctx = ToolContext {
        cwd: dir.path().to_path_buf(),
        ..ToolContext::default()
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

    let apply_patch = registry.get("apply_patch").unwrap().clone();
    apply_patch
        .invoke(
            &ctx,
            serde_json::json!({
                "path": "a.txt",
                "edits": [{"old": "aix", "new": "patch"}]
            }),
        )
        .await
        .unwrap();

    let output = read
        .invoke(&ctx, serde_json::json!({"path": "a.txt"}))
        .await
        .unwrap();
    assert_eq!(output.content, "hello patch");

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
    let registry = build_registry(ToolProfile::Minimal, kernel(dir.path()));
    let ctx = ToolContext {
        cwd: dir.path().to_path_buf(),
        ..ToolContext::default()
    };

    let read = registry.get("read").unwrap().clone();
    let result = read
        .invoke(&ctx, serde_json::json!({"path": "../escape.txt"}))
        .await;
    assert!(result.is_err());
}

#[tokio::test]
async fn glob_and_grep_handle_nested_paths() {
    let dir = tempfile::tempdir().unwrap();
    tokio::fs::create_dir_all(dir.path().join("nested"))
        .await
        .unwrap();
    tokio::fs::write(dir.path().join("nested/b.txt"), "needle")
        .await
        .unwrap();

    let registry = build_registry(ToolProfile::Standard, kernel(dir.path()));
    let ctx = ToolContext {
        cwd: dir.path().to_path_buf(),
        ..ToolContext::default()
    };

    let glob = registry.get("glob").unwrap().clone();
    let output = glob
        .invoke(&ctx, serde_json::json!({"pattern": "**/*.txt"}))
        .await
        .unwrap();
    assert!(output.content.contains("b.txt"));
    assert!(output.content.contains("nested"));

    let grep = registry.get("grep").unwrap().clone();
    let output = grep
        .invoke(&ctx, serde_json::json!({"pattern": "needle"}))
        .await
        .unwrap();
    assert!(output.content.contains("b.txt"));
}

#[tokio::test]
async fn exec_honors_the_requested_working_directory() {
    let dir = tempfile::tempdir().unwrap();
    tokio::fs::create_dir_all(dir.path().join("nested"))
        .await
        .unwrap();

    let registry = build_registry(ToolProfile::Minimal, kernel(dir.path()));
    let ctx = ToolContext {
        cwd: dir.path().to_path_buf(),
        ..ToolContext::default()
    };

    let command = if cfg!(windows) { "cd" } else { "pwd" };
    let exec = registry.get("exec").unwrap().clone();
    let output = exec
        .invoke(
            &ctx,
            serde_json::json!({"command": command, "cwd": "nested"}),
        )
        .await
        .unwrap();
    assert!(output.content.contains("nested"));
}

#[tokio::test]
async fn exec_runs_external_tools_and_reports_errors() {
    let dir = tempfile::tempdir().unwrap();
    let registry = build_registry(ToolProfile::Minimal, kernel(dir.path()));
    let ctx = ToolContext {
        cwd: dir.path().to_path_buf(),
        ..ToolContext::default()
    };

    let exec = registry.get("exec").unwrap().clone();
    let output = exec
        .invoke(&ctx, serde_json::json!({"command": "cargo --version"}))
        .await
        .unwrap();
    assert!(!output.is_error);
    assert!(output.content.contains("cargo"));

    let output = exec
        .invoke(&ctx, serde_json::json!({"command": "exit 1"}))
        .await
        .unwrap();
    assert!(output.is_error);
    assert!(output.content.contains("[exit] 1"));
}

#[tokio::test]
async fn glob_and_grep_honor_cancellation() {
    let dir = tempfile::tempdir().unwrap();
    tokio::fs::write(dir.path().join("a.txt"), "needle")
        .await
        .unwrap();

    let registry = build_registry(ToolProfile::Standard, kernel(dir.path()));
    let ctx = ToolContext {
        cwd: dir.path().to_path_buf(),
        ..ToolContext::default()
    };
    ctx.cancel.cancel();

    let glob = registry.get("glob").unwrap().clone();
    let result = glob
        .invoke(&ctx, serde_json::json!({"pattern": "*.txt"}))
        .await;
    assert!(result.is_err());

    let grep = registry.get("grep").unwrap().clone();
    let result = grep
        .invoke(&ctx, serde_json::json!({"pattern": "needle"}))
        .await;
    assert!(result.is_err());
}

#[tokio::test]
async fn read_supports_line_and_column_ranges() {
    let dir = tempfile::tempdir().unwrap();
    tokio::fs::write(dir.path().join("a.txt"), "hello\nworld\n")
        .await
        .unwrap();
    let registry = build_registry(ToolProfile::Minimal, kernel(dir.path()));
    let ctx = ToolContext {
        cwd: dir.path().to_path_buf(),
        ..ToolContext::default()
    };

    let read = registry.get("read").unwrap().clone();
    let output = read
        .invoke(
            &ctx,
            serde_json::json!({"path": "a.txt", "offset": 1, "limit": 1, "column": 2}),
        )
        .await
        .unwrap();
    assert_eq!(output.content, "rld");
}
