use std::path::Path;
use std::sync::Arc;

use aix_core::policy::{AllowAll, WorkspacePolicy};
use aix_core::primitive::{Kernel, Primitive, ReadRouter};
use aix_core::tool::ToolContext;
use aix_primitives::{FsSearch, OsExec, OsRead, OsWrite};
use aix_tools::{ToolProfile, build_registry};

fn reader(root: &Path) -> Arc<dyn Primitive> {
    Arc::new(
        ReadRouter::new(Arc::new(OsRead::new(root.to_path_buf())))
            .with_engine(Arc::new(FsSearch::new(root.to_path_buf()))),
    )
}

fn kernel(root: &Path) -> Arc<Kernel> {
    Arc::new(Kernel::new(
        reader(root),
        Arc::new(OsWrite::new(root.to_path_buf())),
        Arc::new(OsExec::new(root.to_path_buf())),
        Arc::new(AllowAll),
    ))
}

fn workspace_kernel(root: &Path) -> Arc<Kernel> {
    Arc::new(Kernel::new(
        reader(root),
        Arc::new(OsWrite::new(root.to_path_buf())),
        Arc::new(OsExec::new(root.to_path_buf())),
        Arc::new(WorkspacePolicy::new(root.to_path_buf(), true)),
    ))
}

fn context(dir: &Path) -> ToolContext {
    ToolContext {
        cwd: dir.to_path_buf(),
        ..ToolContext::default()
    }
}

#[tokio::test]
async fn standard_registry_supports_core_workflow() {
    let dir = tempfile::tempdir().unwrap();
    let registry = build_registry(ToolProfile::Standard, kernel(dir.path()));
    let ctx = context(dir.path());
    assert_eq!(registry.len(), 10);

    let tool = |name: &str| registry.get(name).unwrap().clone();
    let write = tool("write");
    let read = tool("read");

    write
        .invoke(
            &ctx,
            serde_json::json!({"path": "a.txt", "content": "hello world"}),
        )
        .await
        .unwrap();
    let output = read
        .invoke(&ctx, serde_json::json!({"path": "a.txt"}))
        .await
        .unwrap();
    assert_eq!(output.content, "hello world");

    tool("edit")
        .invoke(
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

    tool("patch")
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

    let output = read
        .invoke(&ctx, serde_json::json!({"path": "."}))
        .await
        .unwrap();
    assert_eq!(output.content, "a.txt");

    let output = tool("glob")
        .invoke(&ctx, serde_json::json!({"pattern": "*.txt"}))
        .await
        .unwrap();
    assert_eq!(output.content, "a.txt");

    let output = tool("grep")
        .invoke(&ctx, serde_json::json!({"pattern": "hello"}))
        .await
        .unwrap();
    assert_eq!(output.content, "a.txt:1:1: hello patch");

    let output = tool("stat")
        .invoke(&ctx, serde_json::json!({"path": "a.txt"}))
        .await
        .unwrap();
    assert!(output.content.starts_with("type: file\n"));

    assert!(registry.get("exec").is_some());
}

#[tokio::test]
async fn minimal_registry_exposes_only_the_atoms() {
    let dir = tempfile::tempdir().unwrap();
    let registry = build_registry(ToolProfile::Minimal, kernel(dir.path()));
    let names: Vec<&str> = registry.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["exec", "read", "write"]);
}

#[tokio::test]
async fn rejects_paths_outside_the_workspace() {
    let dir = tempfile::tempdir().unwrap();
    let registry = build_registry(ToolProfile::Standard, workspace_kernel(dir.path()));
    let ctx = context(dir.path());

    for (name, args) in [
        ("read", serde_json::json!({"path": "../escape.txt"})),
        (
            "glob",
            serde_json::json!({"pattern": "*.rs", "path": "../"}),
        ),
        (
            "grep",
            serde_json::json!({"pattern": "secret", "path": "../"}),
        ),
        ("stat", serde_json::json!({"path": "../escape.txt"})),
        (
            "write",
            serde_json::json!({"path": "../escape.txt", "content": "x"}),
        ),
    ] {
        let result = registry.get(name).unwrap().invoke(&ctx, args).await;
        assert!(result.is_err(), "`{name}` should reject escapes");
    }
}

#[tokio::test]
async fn grep_reports_files_counts_and_occurrences() {
    let dir = tempfile::tempdir().unwrap();
    tokio::fs::write(dir.path().join("a.txt"), "foo bar foo\n")
        .await
        .unwrap();
    tokio::fs::write(dir.path().join("b.txt"), "foo\n")
        .await
        .unwrap();

    let registry = build_registry(ToolProfile::Standard, kernel(dir.path()));
    let ctx = context(dir.path());

    let output = registry
        .get("grep")
        .unwrap()
        .invoke(
            &ctx,
            serde_json::json!({"pattern": "foo", "files_only": true}),
        )
        .await
        .unwrap();
    assert_eq!(output.content, "a.txt\nb.txt");

    let output = registry
        .get("grep")
        .unwrap()
        .invoke(&ctx, serde_json::json!({"pattern": "foo", "count": true}))
        .await
        .unwrap();
    assert_eq!(output.content, "a.txt: 1\nb.txt: 1");

    let output = registry
        .get("grep")
        .unwrap()
        .invoke(
            &ctx,
            serde_json::json!({"pattern": "foo", "only_matching": true}),
        )
        .await
        .unwrap();
    assert_eq!(
        output.content,
        "a.txt:1:1: foo\na.txt:1:9: foo\nb.txt:1:1: foo"
    );
}

#[tokio::test]
async fn writes_edits_moves_and_deletes() {
    let dir = tempfile::tempdir().unwrap();
    let registry = build_registry(ToolProfile::Standard, kernel(dir.path()));
    let ctx = context(dir.path());

    registry
        .get("write")
        .unwrap()
        .invoke(
            &ctx,
            serde_json::json!({"path": "a.txt", "content": "one two"}),
        )
        .await
        .unwrap();
    registry
        .get("edit")
        .unwrap()
        .invoke(
            &ctx,
            serde_json::json!({"path": "a.txt", "old": "two", "new": "three"}),
        )
        .await
        .unwrap();
    registry
        .get("move")
        .unwrap()
        .invoke(&ctx, serde_json::json!({"from": "a.txt", "to": "b.txt"}))
        .await
        .unwrap();
    assert_eq!(
        tokio::fs::read_to_string(dir.path().join("b.txt"))
            .await
            .unwrap(),
        "one three"
    );

    let output = registry
        .get("delete")
        .unwrap()
        .invoke(&ctx, serde_json::json!({"path": "b.txt"}))
        .await
        .unwrap();
    assert_eq!(output.content, "deleted b.txt");
    assert!(!dir.path().join("b.txt").exists());
}

#[tokio::test]
async fn exec_feeds_standard_input() {
    let dir = tempfile::tempdir().unwrap();
    let registry = build_registry(ToolProfile::Minimal, kernel(dir.path()));
    let command = if cfg!(windows) { "findstr ." } else { "cat" };
    let output = registry
        .get("exec")
        .unwrap()
        .invoke(
            &context(dir.path()),
            serde_json::json!({"command": command, "stdin": "piped input\n"}),
        )
        .await
        .unwrap();
    assert!(output.content.contains("piped input"));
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
    let ctx = context(dir.path());

    let output = registry
        .get("glob")
        .unwrap()
        .invoke(&ctx, serde_json::json!({"pattern": "**/*.txt"}))
        .await
        .unwrap();
    assert_eq!(output.content, "nested/b.txt");

    let output = registry
        .get("grep")
        .unwrap()
        .invoke(&ctx, serde_json::json!({"pattern": "needle"}))
        .await
        .unwrap();
    assert_eq!(output.content, "nested/b.txt:1:1: needle");
}

#[tokio::test]
async fn grep_supports_regex_and_scope() {
    let dir = tempfile::tempdir().unwrap();
    tokio::fs::create_dir_all(dir.path().join("src/generated"))
        .await
        .unwrap();
    tokio::fs::write(dir.path().join("src/main.rs"), "fn main() {}\n")
        .await
        .unwrap();
    tokio::fs::write(dir.path().join("src/generated/out.rs"), "fn out() {}\n")
        .await
        .unwrap();
    tokio::fs::write(dir.path().join("notes.txt"), "fn notes() {}\n")
        .await
        .unwrap();

    let registry = build_registry(ToolProfile::Standard, kernel(dir.path()));
    let output = registry
        .get("grep")
        .unwrap()
        .invoke(
            &context(dir.path()),
            serde_json::json!({
                "pattern": "fn\\s+\\w+",
                "regex": true,
                "include": ["src/**/*.rs"],
                "exclude": ["src/generated/**"]
            }),
        )
        .await
        .unwrap();

    assert_eq!(output.content, "src/main.rs:1:1: fn main() {}");
}

#[tokio::test]
async fn grep_ranks_and_reports_truncation() {
    let dir = tempfile::tempdir().unwrap();
    tokio::fs::create_dir_all(dir.path().join("src/deep/nested"))
        .await
        .unwrap();
    tokio::fs::write(dir.path().join("src/needle.rs"), "pub fn needle() {}\n")
        .await
        .unwrap();
    tokio::fs::write(dir.path().join("src/deep/nested/usage.rs"), "needle();\n")
        .await
        .unwrap();

    let registry = build_registry(ToolProfile::Standard, kernel(dir.path()));
    let output = registry
        .get("grep")
        .unwrap()
        .invoke(
            &context(dir.path()),
            serde_json::json!({"pattern": "needle", "limit": 1}),
        )
        .await
        .unwrap();

    assert_eq!(output.metadata["total"].as_u64(), Some(2));
    assert_eq!(output.metadata["truncated"].as_bool(), Some(true));
    let lines: Vec<&str> = output.content.lines().collect();
    assert_eq!(lines[0], "src/needle.rs:1:8: pub fn needle() {}");
    assert!(lines[1].starts_with("[showing 1 of 2 matches"));
}

#[tokio::test]
async fn grep_supports_types_whole_word_and_invert() {
    let dir = tempfile::tempdir().unwrap();
    tokio::fs::create_dir_all(dir.path().join("src"))
        .await
        .unwrap();
    tokio::fs::write(dir.path().join("src/a.rs"), "cat\nscatter\ncat\n")
        .await
        .unwrap();
    tokio::fs::write(dir.path().join("notes.txt"), "cat\n")
        .await
        .unwrap();

    let registry = build_registry(ToolProfile::Standard, kernel(dir.path()));
    let ctx = context(dir.path());

    let output = registry
        .get("grep")
        .unwrap()
        .invoke(
            &ctx,
            serde_json::json!({"pattern": "cat", "types": ["rust"], "whole_word": true}),
        )
        .await
        .unwrap();
    assert_eq!(output.content, "src/a.rs:1:1: cat\nsrc/a.rs:3:1: cat");

    let output = registry
        .get("grep")
        .unwrap()
        .invoke(
            &ctx,
            serde_json::json!({"pattern": "cat", "invert": true, "types": ["rust"], "whole_word": true}),
        )
        .await
        .unwrap();
    assert_eq!(output.content, "src/a.rs:2:1: scatter");
}

#[tokio::test]
async fn glob_filters_by_type() {
    let dir = tempfile::tempdir().unwrap();
    tokio::fs::write(dir.path().join("a.rs"), "fn main() {}")
        .await
        .unwrap();
    tokio::fs::write(dir.path().join("b.txt"), "text")
        .await
        .unwrap();

    let registry = build_registry(ToolProfile::Standard, kernel(dir.path()));
    let output = registry
        .get("glob")
        .unwrap()
        .invoke(&context(dir.path()), serde_json::json!({"types": ["rust"]}))
        .await
        .unwrap();
    assert_eq!(output.content, "a.rs");

    let output = registry
        .get("glob")
        .unwrap()
        .invoke(
            &context(dir.path()),
            serde_json::json!({"pattern": "*.txt", "types": ["rust"]}),
        )
        .await
        .unwrap();
    assert!(output.content.is_empty());
}

#[tokio::test]
async fn glob_and_grep_honor_cancellation() {
    let dir = tempfile::tempdir().unwrap();
    tokio::fs::write(dir.path().join("a.txt"), "needle")
        .await
        .unwrap();

    let registry = build_registry(ToolProfile::Standard, kernel(dir.path()));
    let ctx = context(dir.path());
    ctx.cancel.cancel();

    let result = registry
        .get("glob")
        .unwrap()
        .invoke(&ctx, serde_json::json!({"pattern": "*.txt"}))
        .await;
    assert!(result.is_err());

    let result = registry
        .get("grep")
        .unwrap()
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

    let output = registry
        .get("read")
        .unwrap()
        .invoke(
            &context(dir.path()),
            serde_json::json!({"path": "a.txt", "offset": 1, "limit": 1, "column": 2}),
        )
        .await
        .unwrap();
    assert_eq!(output.content, "rld");
}

#[tokio::test]
async fn exec_honors_the_requested_working_directory() {
    let dir = tempfile::tempdir().unwrap();
    tokio::fs::create_dir_all(dir.path().join("nested"))
        .await
        .unwrap();

    let registry = build_registry(ToolProfile::Minimal, kernel(dir.path()));
    let command = if cfg!(windows) { "cd" } else { "pwd" };
    let output = registry
        .get("exec")
        .unwrap()
        .invoke(
            &context(dir.path()),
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
    let ctx = context(dir.path());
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
