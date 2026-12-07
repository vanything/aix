use std::sync::Arc;

use schemars::JsonSchema;
use serde::Deserialize;

use aix_core::primitive::{Action, Kernel, PatchEdit, PrimitiveRequest, WriteRequest};
use aix_core::tool::{Command, ToolContext, ToolError};

use crate::command::{Entry, entry};
use crate::render::render;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct WriteArgs {
    /// File path, resolved against the workspace.
    pub path: String,
    /// Content to write.
    pub content: String,
    /// Append to the file instead of overwriting it.
    #[serde(default)]
    pub append: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EditArgs {
    /// File path, resolved against the workspace.
    pub path: String,
    /// Exact text to replace; it must occur in the file.
    pub old: String,
    /// Replacement text.
    pub new: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct PatchEditArgs {
    /// Exact text to replace; it must occur in the file.
    pub old: String,
    /// Replacement text.
    pub new: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct PatchArgs {
    /// File path, resolved against the workspace.
    pub path: String,
    /// Ordered replacements; nothing is written unless every replacement matches.
    pub edits: Vec<PatchEditArgs>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeleteArgs {
    /// File, symlink, or directory path, resolved against the workspace.
    pub path: String,
    /// Delete a non-empty directory and everything inside it.
    #[serde(default)]
    pub recursive: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct MoveArgs {
    /// Source path, resolved against the workspace.
    pub from: String,
    /// Destination path, resolved against the workspace.
    pub to: String,
}

pub fn commands(kernel: &Arc<Kernel>) -> Vec<Entry> {
    vec![
        entry(
            Command {
                name: "write",
                description: "Create or overwrite a text file, or append to it.",
                action: Action::Write,
                bind: write_bind,
            },
            kernel,
            render,
        ),
        entry(
            Command {
                name: "edit",
                description: "Replace one exact string in a text file. Read the file first so `old` matches exactly.",
                action: Action::Replace,
                bind: edit_bind,
            },
            kernel,
            render,
        ),
        entry(
            Command {
                name: "patch",
                description: "Apply several exact string replacements to one text file atomically; nothing is written unless every replacement matches.",
                action: Action::Patch,
                bind: patch_bind,
            },
            kernel,
            render,
        ),
        entry(
            Command {
                name: "delete",
                description: "Delete a file, a symbolic link, or an empty directory. Set `recursive` to delete a directory and its contents.",
                action: Action::Delete,
                bind: delete_bind,
            },
            kernel,
            render,
        ),
        entry(
            Command {
                name: "move",
                description: "Move or rename a file or directory inside the workspace.",
                action: Action::Move,
                bind: move_bind,
            },
            kernel,
            render,
        ),
    ]
}

fn write_bind(_ctx: &ToolContext, args: WriteArgs) -> Result<PrimitiveRequest, ToolError> {
    Ok(PrimitiveRequest::Write(WriteRequest::write(
        args.path,
        args.content.into_bytes(),
        args.append,
    )))
}

fn edit_bind(_ctx: &ToolContext, args: EditArgs) -> Result<PrimitiveRequest, ToolError> {
    if args.old.is_empty() {
        return Err(ToolError::InvalidArguments(
            "old must not be empty".to_string(),
        ));
    }
    Ok(PrimitiveRequest::Write(WriteRequest::replace(
        args.path, args.old, args.new,
    )))
}

fn patch_bind(_ctx: &ToolContext, args: PatchArgs) -> Result<PrimitiveRequest, ToolError> {
    if args.edits.is_empty() {
        return Err(ToolError::InvalidArguments(
            "edits must not be empty".to_string(),
        ));
    }
    let edits = args
        .edits
        .into_iter()
        .map(|edit| PatchEdit {
            old: edit.old,
            new: edit.new,
        })
        .collect();
    Ok(PrimitiveRequest::Write(WriteRequest::patch(
        args.path, edits,
    )))
}

fn delete_bind(_ctx: &ToolContext, args: DeleteArgs) -> Result<PrimitiveRequest, ToolError> {
    Ok(PrimitiveRequest::Write(WriteRequest::delete(
        args.path,
        args.recursive.unwrap_or(false),
    )))
}

fn move_bind(_ctx: &ToolContext, args: MoveArgs) -> Result<PrimitiveRequest, ToolError> {
    Ok(PrimitiveRequest::Write(WriteRequest::move_to(
        args.from, args.to,
    )))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::registry::{ToolProfile, build_registry};
    use crate::test_support;

    fn context(dir: &std::path::Path) -> ToolContext {
        ToolContext {
            cwd: dir.to_path_buf(),
            ..ToolContext::default()
        }
    }

    async fn file_content(dir: &std::path::Path, name: &str) -> String {
        tokio::fs::read_to_string(dir.join(name)).await.unwrap()
    }

    #[tokio::test]
    async fn write_creates_and_appends() {
        let dir = tempfile::tempdir().unwrap();
        let registry = build_registry(ToolProfile::Standard, test_support::kernel(dir.path()));
        let ctx = context(dir.path());
        let tool = registry.get("write").unwrap().clone();

        tool.invoke(&ctx, json!({"path": "a.txt", "content": "one"}))
            .await
            .unwrap();
        tool.invoke(
            &ctx,
            json!({"path": "a.txt", "content": "-two", "append": true}),
        )
        .await
        .unwrap();

        assert_eq!(file_content(dir.path(), "a.txt").await, "one-two");
    }

    #[tokio::test]
    async fn edit_replaces_the_first_match() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("a.txt"), "foo bar foo")
            .await
            .unwrap();
        let registry = build_registry(ToolProfile::Standard, test_support::kernel(dir.path()));

        let output = registry
            .get("edit")
            .unwrap()
            .invoke(
                &context(dir.path()),
                json!({"path": "a.txt", "old": "foo", "new": "baz"}),
            )
            .await
            .unwrap();

        assert_eq!(output.content, "edited a.txt");
        assert_eq!(output.metadata["edits"].as_u64(), Some(1));
        assert_eq!(file_content(dir.path(), "a.txt").await, "baz bar foo");
    }

    #[tokio::test]
    async fn patch_applies_all_edits_atomically() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("a.txt"), "one two three")
            .await
            .unwrap();
        let registry = build_registry(ToolProfile::Standard, test_support::kernel(dir.path()));

        let output = registry
            .get("patch")
            .unwrap()
            .invoke(
                &context(dir.path()),
                json!({
                    "path": "a.txt",
                    "edits": [
                        {"old": "one", "new": "1"},
                        {"old": "three", "new": "3"}
                    ]
                }),
            )
            .await
            .unwrap();

        assert_eq!(output.metadata["edits"].as_u64(), Some(2));
        assert_eq!(file_content(dir.path(), "a.txt").await, "1 two 3");
    }

    #[tokio::test]
    async fn delete_removes_files_and_directories() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("nested/deep")).unwrap();
        std::fs::write(dir.path().join("nested/deep/a.txt"), "x").unwrap();
        std::fs::write(dir.path().join("b.txt"), "x").unwrap();
        let registry = build_registry(ToolProfile::Standard, test_support::kernel(dir.path()));
        let ctx = context(dir.path());
        let delete = registry.get("delete").unwrap().clone();

        let output = delete.invoke(&ctx, json!({"path": "b.txt"})).await.unwrap();
        assert_eq!(output.content, "deleted b.txt");
        assert!(!dir.path().join("b.txt").exists());

        let output = delete
            .invoke(&ctx, json!({"path": "nested", "recursive": true}))
            .await
            .unwrap();
        assert_eq!(output.content, "deleted nested");
        assert!(!dir.path().join("nested").exists());
    }

    #[tokio::test]
    async fn move_renames_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("a.txt"), "moved").unwrap();
        let registry = build_registry(ToolProfile::Standard, test_support::kernel(dir.path()));

        let output = registry
            .get("move")
            .unwrap()
            .invoke(
                &context(dir.path()),
                json!({"from": "a.txt", "to": "src/b.txt"}),
            )
            .await
            .unwrap();

        assert_eq!(output.content, "moved to src/b.txt");
        assert!(!dir.path().join("a.txt").exists());
        assert_eq!(file_content(dir.path(), "src/b.txt").await, "moved");
    }

    #[tokio::test]
    async fn patch_writes_nothing_when_an_edit_does_not_match() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("a.txt"), "original")
            .await
            .unwrap();
        let registry = build_registry(ToolProfile::Standard, test_support::kernel(dir.path()));

        let result = registry
            .get("patch")
            .unwrap()
            .invoke(
                &context(dir.path()),
                json!({"path": "a.txt", "edits": [{"old": "missing", "new": "x"}]}),
            )
            .await;

        assert!(result.is_err());
        assert_eq!(file_content(dir.path(), "a.txt").await, "original");
    }

    #[tokio::test]
    async fn edit_rejects_an_empty_old_string() {
        let dir = tempfile::tempdir().unwrap();
        let registry = build_registry(ToolProfile::Standard, test_support::kernel(dir.path()));

        let result = registry
            .get("edit")
            .unwrap()
            .invoke(
                &context(dir.path()),
                json!({"path": "a.txt", "old": "", "new": "x"}),
            )
            .await;

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn patch_rejects_an_empty_edit_list() {
        let dir = tempfile::tempdir().unwrap();
        let registry = build_registry(ToolProfile::Standard, test_support::kernel(dir.path()));

        let result = registry
            .get("patch")
            .unwrap()
            .invoke(&context(dir.path()), json!({"path": "a.txt", "edits": []}))
            .await;

        assert!(result.is_err());
    }
}
