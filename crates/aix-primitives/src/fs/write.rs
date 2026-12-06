use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use tokio::io::AsyncWriteExt;

use aix_core::primitive::{
    Capability, Primitive, PrimitiveError, PrimitiveOutput, PrimitiveRequest, WriteOutput,
    resolve_within,
};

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

        let path = resolve_within(&self.root, &request.path)
            .ok_or_else(|| PrimitiveError::Escaped(request.path.display().to_string()))?;

        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
            let canonical_parent = tokio::fs::canonicalize(parent).await?;
            if !canonical_parent.starts_with(&self.canonical_root) {
                return Err(PrimitiveError::Escaped(request.path.display().to_string()));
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
                    return Err(PrimitiveError::Escaped(request.path.display().to_string()));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }

        if request.append {
            let mut file = tokio::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .await?;
            file.write_all(&request.content).await?;
        } else {
            let file_name = path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| "aix".to_string());
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0);
            let temp =
                path.with_file_name(format!(".{file_name}.{}.{nanos}.tmp", std::process::id()));

            tokio::fs::write(&temp, &request.content).await?;
            if let Ok(metadata) = tokio::fs::metadata(&path).await
                && let Err(error) = tokio::fs::set_permissions(&temp, metadata.permissions()).await
            {
                let _ = tokio::fs::remove_file(&temp).await;
                return Err(error.into());
            }
            if let Err(error) = tokio::fs::rename(&temp, &path).await {
                let _ = tokio::fs::remove_file(&temp).await;
                return Err(error.into());
            }
        }

        Ok(PrimitiveOutput::Write(WriteOutput {
            bytes_written: request.content.len(),
        }))
    }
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
            WriteRequest {
                path: PathBuf::from("nested/a.txt"),
                content: b"one".to_vec(),
                append: false,
            },
        )
        .await
        .unwrap();
        write(
            &writer,
            WriteRequest {
                path: PathBuf::from("nested/a.txt"),
                content: b"-two".to_vec(),
                append: true,
            },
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
        let path = PathBuf::from("a.txt");

        write(
            &writer,
            WriteRequest {
                path: path.clone(),
                content: b"old".to_vec(),
                append: false,
            },
        )
        .await
        .unwrap();
        write(
            &writer,
            WriteRequest {
                path: path.clone(),
                content: b"new content".to_vec(),
                append: false,
            },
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
            WriteRequest {
                path: PathBuf::from("data.bin"),
                content: bytes.clone(),
                append: false,
            },
        )
        .await
        .unwrap();

        assert_eq!(
            tokio::fs::read(dir.path().join("data.bin")).await.unwrap(),
            bytes
        );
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
            WriteRequest {
                path: PathBuf::from("link.txt"),
                content: b"overwritten".to_vec(),
                append: false,
            },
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
            WriteRequest {
                path: PathBuf::from("link.txt"),
                content: b"overwritten".to_vec(),
                append: false,
            },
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
