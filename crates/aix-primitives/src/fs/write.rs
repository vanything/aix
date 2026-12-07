use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use tokio::io::AsyncWriteExt;

use aix_core::primitive::{
    Capability, PatchEdit, Primitive, PrimitiveError, PrimitiveOutput, PrimitiveRequest,
    WriteAction, WriteOutput, resolve_within,
};

mod patch;

use patch::{apply_edits, read_text};

pub struct OsWrite {
    root: PathBuf,
    canonical_root: PathBuf,
}

impl OsWrite {
    pub fn new(root: PathBuf) -> Self {
        let canonical_root = std::fs::canonicalize(&root).unwrap_or_else(|_| root.clone());
        Self {
            root,
            canonical_root,
        }
    }

    async fn resolve_target(&self, requested: &Path) -> Result<PathBuf, PrimitiveError> {
        let displayed = requested.display().to_string();
        let path = resolve_within(&self.root, requested)
            .ok_or_else(|| PrimitiveError::Escaped(displayed.clone()))?;

        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
            let canonical_parent = tokio::fs::canonicalize(parent).await?;
            if !canonical_parent.starts_with(&self.canonical_root) {
                return Err(PrimitiveError::Escaped(displayed));
            }
        }

        match tokio::fs::symlink_metadata(&path).await {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() {
                    return Err(PrimitiveError::Escaped(
                        "refusing to write through a symlink".to_string(),
                    ));
                }
                let canonical = tokio::fs::canonicalize(&path).await?;
                if !canonical.starts_with(&self.canonical_root) {
                    return Err(PrimitiveError::Escaped(displayed));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }

        Ok(path)
    }

    async fn resolve_entry(&self, requested: &Path) -> Result<PathBuf, PrimitiveError> {
        let displayed = requested.display().to_string();
        let path = resolve_within(&self.root, requested)
            .ok_or_else(|| PrimitiveError::Escaped(displayed.clone()))?;
        let parent = path
            .parent()
            .ok_or_else(|| PrimitiveError::Failed(displayed.clone()))?;
        let canonical_parent = tokio::fs::canonicalize(parent).await?;
        if !canonical_parent.starts_with(&self.canonical_root) {
            return Err(PrimitiveError::Escaped(displayed));
        }
        Ok(path)
    }
}

#[async_trait]
impl Primitive for OsWrite {
    fn capability(&self) -> Capability {
        Capability::Write
    }

    async fn invoke(&self, request: PrimitiveRequest) -> Result<PrimitiveOutput, PrimitiveError> {
        let PrimitiveRequest::Write(request) = request else {
            return Err(PrimitiveError::Unsupported(
                "write primitive received a non-write request".to_string(),
            ));
        };

        match request.action {
            WriteAction::Delete { recursive } => {
                let path = self.resolve_entry(&request.path).await?;
                delete_entry(&path, recursive).await?;
                return Ok(PrimitiveOutput::Write(WriteOutput {
                    bytes_written: 0,
                    edits_applied: 0,
                }));
            }
            WriteAction::Move { from } => {
                let source = self.resolve_entry(&from).await?;
                let target = self.resolve_target(&request.path).await?;
                move_entry(&source, &target).await?;
                return Ok(PrimitiveOutput::Write(WriteOutput {
                    bytes_written: 0,
                    edits_applied: 0,
                }));
            }
            _ => {}
        }

        let path = self.resolve_target(&request.path).await?;
        let (content, edits_applied) = match request.action {
            WriteAction::Write { content, append } => {
                if append {
                    append_bytes(&path, &content).await?;
                    return Ok(PrimitiveOutput::Write(WriteOutput {
                        bytes_written: content.len(),
                        edits_applied: 0,
                    }));
                }
                (content, 0)
            }
            WriteAction::Replace { old, new } => {
                let current = read_text(&path).await?;
                let updated = apply_edits(&current, &[PatchEdit { old, new }])?;
                (updated.into_bytes(), 1)
            }
            WriteAction::Patch { edits } => {
                if edits.is_empty() {
                    return Err(PrimitiveError::Failed(
                        "patch requires at least one edit".to_string(),
                    ));
                }
                let current = read_text(&path).await?;
                let updated = apply_edits(&current, &edits)?;
                let count = edits.len();
                (updated.into_bytes(), count)
            }
            _ => {
                return Err(PrimitiveError::Unsupported(
                    "unsupported write action".to_string(),
                ));
            }
        };

        write_atomic(&path, &content).await?;
        Ok(PrimitiveOutput::Write(WriteOutput {
            bytes_written: content.len(),
            edits_applied,
        }))
    }
}

async fn delete_entry(path: &Path, recursive: bool) -> Result<(), PrimitiveError> {
    let metadata = tokio::fs::symlink_metadata(path).await?;
    if metadata.file_type().is_dir() {
        if recursive {
            tokio::fs::remove_dir_all(path).await?;
        } else {
            tokio::fs::remove_dir(path).await?;
        }
    } else {
        tokio::fs::remove_file(path).await?;
    }
    Ok(())
}

async fn move_entry(from: &Path, to: &Path) -> Result<(), PrimitiveError> {
    match tokio::fs::rename(from, to).await {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::CrossesDevices => {
            let metadata = tokio::fs::symlink_metadata(from).await?;
            if metadata.is_dir() {
                return Err(PrimitiveError::Failed(
                    "cannot move a directory across devices".to_string(),
                ));
            }
            tokio::fs::copy(from, to).await?;
            tokio::fs::remove_file(from).await?;
            Ok(())
        }
        Err(error) => Err(error.into()),
    }
}

async fn append_bytes(path: &Path, content: &[u8]) -> Result<(), PrimitiveError> {
    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .await?;
    file.write_all(content).await?;
    Ok(())
}

async fn write_atomic(path: &Path, content: &[u8]) -> Result<(), PrimitiveError> {
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "aix".to_string());
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let temp = path.with_file_name(format!(".{file_name}.{}.{nanos}.tmp", std::process::id()));

    tokio::fs::write(&temp, content).await?;
    if let Ok(metadata) = tokio::fs::metadata(path).await
        && let Err(error) = tokio::fs::set_permissions(&temp, metadata.permissions()).await
    {
        let _ = tokio::fs::remove_file(&temp).await;
        return Err(error.into());
    }
    if let Err(error) = tokio::fs::rename(&temp, path).await {
        let _ = tokio::fs::remove_file(&temp).await;
        return Err(error.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use aix_core::primitive::WriteRequest;

    async fn write(writer: &OsWrite, request: WriteRequest) -> Result<WriteOutput, PrimitiveError> {
        match writer.invoke(PrimitiveRequest::Write(request)).await? {
            PrimitiveOutput::Write(output) => Ok(output),
            _ => panic!("unexpected primitive output"),
        }
    }

    #[tokio::test]
    async fn writes_and_appends() {
        let dir = tempfile::tempdir().unwrap();
        let writer = OsWrite::new(dir.path().to_path_buf());

        write(
            &writer,
            WriteRequest::write("nested/a.txt", b"one".to_vec(), false),
        )
        .await
        .unwrap();
        write(
            &writer,
            WriteRequest::write("nested/a.txt", b"-two".to_vec(), true),
        )
        .await
        .unwrap();

        let content = tokio::fs::read_to_string(dir.path().join("nested/a.txt"))
            .await
            .unwrap();
        assert_eq!(content, "one-two");
    }

    #[tokio::test]
    async fn overwrites_atomically_without_temp_files() {
        let dir = tempfile::tempdir().unwrap();
        let writer = OsWrite::new(dir.path().to_path_buf());

        write(
            &writer,
            WriteRequest::write("a.txt", b"old".to_vec(), false),
        )
        .await
        .unwrap();
        write(
            &writer,
            WriteRequest::write("a.txt", b"new content".to_vec(), false),
        )
        .await
        .unwrap();

        let content = tokio::fs::read_to_string(dir.path().join("a.txt"))
            .await
            .unwrap();
        assert_eq!(content, "new content");

        let mut entries = tokio::fs::read_dir(dir.path()).await.unwrap();
        while let Some(entry) = entries.next_entry().await.unwrap() {
            let name = entry.file_name();
            assert!(!name.to_string_lossy().ends_with(".tmp"));
        }
    }

    #[tokio::test]
    async fn writes_arbitrary_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let writer = OsWrite::new(dir.path().to_path_buf());
        let bytes = vec![0_u8, 255, 1, 2];

        write(
            &writer,
            WriteRequest::write("data.bin", bytes.clone(), false),
        )
        .await
        .unwrap();

        assert_eq!(
            tokio::fs::read(dir.path().join("data.bin")).await.unwrap(),
            bytes
        );
    }

    #[tokio::test]
    async fn replaces_one_exact_string() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("a.txt"), "foo bar foo")
            .await
            .unwrap();
        let writer = OsWrite::new(dir.path().to_path_buf());

        let output = write(&writer, WriteRequest::replace("a.txt", "foo", "baz"))
            .await
            .unwrap();
        assert_eq!(output.edits_applied, 1);
        assert_eq!(
            tokio::fs::read_to_string(dir.path().join("a.txt"))
                .await
                .unwrap(),
            "baz bar foo"
        );
    }

    #[tokio::test]
    async fn preserves_crlf_and_bom_when_editing() {
        let dir = tempfile::tempdir().unwrap();
        let original = "\u{feff}alpha\r\nbeta\r\n";
        tokio::fs::write(dir.path().join("a.txt"), original)
            .await
            .unwrap();
        let writer = OsWrite::new(dir.path().to_path_buf());

        write(&writer, WriteRequest::replace("a.txt", "beta", "gamma"))
            .await
            .unwrap();

        assert_eq!(
            tokio::fs::read_to_string(dir.path().join("a.txt"))
                .await
                .unwrap(),
            "\u{feff}alpha\r\ngamma\r\n"
        );
    }

    #[tokio::test]
    async fn a_failed_replacement_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("a.txt"), "original")
            .await
            .unwrap();
        let writer = OsWrite::new(dir.path().to_path_buf());

        let result = write(&writer, WriteRequest::replace("a.txt", "missing", "x")).await;
        assert!(matches!(result, Err(PrimitiveError::Failed(_))));
        assert_eq!(
            tokio::fs::read_to_string(dir.path().join("a.txt"))
                .await
                .unwrap(),
            "original"
        );
    }

    #[tokio::test]
    async fn applies_patches_in_order_atomically() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("a.txt"), "one two three")
            .await
            .unwrap();
        let writer = OsWrite::new(dir.path().to_path_buf());
        let edits = vec![
            PatchEdit {
                old: "one".to_string(),
                new: "1".to_string(),
            },
            PatchEdit {
                old: "three".to_string(),
                new: "3".to_string(),
            },
        ];

        let output = write(&writer, WriteRequest::patch("a.txt", edits))
            .await
            .unwrap();
        assert_eq!(output.edits_applied, 2);
        assert_eq!(
            tokio::fs::read_to_string(dir.path().join("a.txt"))
                .await
                .unwrap(),
            "1 two 3"
        );
    }

    #[tokio::test]
    async fn rejects_empty_patches() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("a.txt"), "x")
            .await
            .unwrap();
        let writer = OsWrite::new(dir.path().to_path_buf());
        let result = write(&writer, WriteRequest::patch("a.txt", Vec::new())).await;
        assert!(matches!(result, Err(PrimitiveError::Failed(_))));
    }

    #[tokio::test]
    async fn refuses_to_edit_non_utf8_files() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("a.bin"), [0xff_u8, 0xfe, 0x00])
            .await
            .unwrap();
        let writer = OsWrite::new(dir.path().to_path_buf());
        let result = write(&writer, WriteRequest::replace("a.bin", "a", "b")).await;
        assert!(matches!(result, Err(PrimitiveError::Failed(_))));
    }

    #[tokio::test]
    async fn deletes_files_and_directories() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::create_dir_all(dir.path().join("nested/deep"))
            .await
            .unwrap();
        tokio::fs::write(dir.path().join("nested/deep/a.txt"), "x")
            .await
            .unwrap();
        tokio::fs::write(dir.path().join("b.txt"), "x")
            .await
            .unwrap();
        let writer = OsWrite::new(dir.path().to_path_buf());

        write(&writer, WriteRequest::delete("b.txt", false))
            .await
            .unwrap();
        assert!(!dir.path().join("b.txt").exists());

        let refused = write(&writer, WriteRequest::delete("nested", false)).await;
        assert!(refused.is_err());

        write(&writer, WriteRequest::delete("nested", true))
            .await
            .unwrap();
        assert!(!dir.path().join("nested").exists());
    }

    #[tokio::test]
    async fn refuses_to_delete_the_workspace_root() {
        let dir = tempfile::tempdir().unwrap();
        let writer = OsWrite::new(dir.path().to_path_buf());
        let result = write(&writer, WriteRequest::delete(".", true)).await;
        assert!(result.is_err());
        assert!(dir.path().exists());
    }

    #[tokio::test]
    async fn moves_files_and_refuses_escapes() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::create_dir_all(dir.path().join("src"))
            .await
            .unwrap();
        tokio::fs::write(dir.path().join("a.txt"), "x")
            .await
            .unwrap();
        let writer = OsWrite::new(dir.path().to_path_buf());

        write(&writer, WriteRequest::move_to("a.txt", "src/b.txt"))
            .await
            .unwrap();
        assert!(!dir.path().join("a.txt").exists());
        assert!(dir.path().join("src/b.txt").exists());

        let escape = write(&writer, WriteRequest::move_to("src/b.txt", "../out.txt")).await;
        assert!(matches!(escape, Err(PrimitiveError::Escaped(_))));
        assert!(dir.path().join("src/b.txt").exists());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn refuses_symlink_write() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        tokio::fs::write(outside.path().join("secret.txt"), "secret")
            .await
            .unwrap();
        tokio::fs::symlink(
            outside.path().join("secret.txt"),
            dir.path().join("link.txt"),
        )
        .await
        .unwrap();

        let writer = OsWrite::new(dir.path().to_path_buf());
        let result = write(
            &writer,
            WriteRequest::write("link.txt", b"overwritten".to_vec(), false),
        )
        .await;
        assert!(matches!(result, Err(PrimitiveError::Escaped(_))));
        assert_eq!(
            tokio::fs::read_to_string(outside.path().join("secret.txt"))
                .await
                .unwrap(),
            "secret"
        );
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn refuses_symlink_write_windows() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        tokio::fs::write(outside.path().join("secret.txt"), "secret")
            .await
            .unwrap();
        if std::os::windows::fs::symlink_file(
            outside.path().join("secret.txt"),
            dir.path().join("link.txt"),
        )
        .is_err()
        {
            eprintln!("skipping: symlink creation is not permitted");
            return;
        }

        let writer = OsWrite::new(dir.path().to_path_buf());
        let result = write(
            &writer,
            WriteRequest::write("link.txt", b"overwritten".to_vec(), false),
        )
        .await;
        assert!(matches!(result, Err(PrimitiveError::Escaped(_))));
        assert_eq!(
            tokio::fs::read_to_string(outside.path().join("secret.txt"))
                .await
                .unwrap(),
            "secret"
        );
    }
}
