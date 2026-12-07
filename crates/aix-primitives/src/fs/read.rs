use std::path::{Path, PathBuf};

use async_trait::async_trait;
use tokio::io::{AsyncBufReadExt, BufReader};

use aix_core::primitive::{
    Capability, DirEntry, Primitive, PrimitiveError, PrimitiveOutput, PrimitiveRequest, ReadAction,
    ReadOutput, resolve_within,
};

mod discover;
mod inspect;

const MAX_READ_LINES: usize = 4000;

pub struct OsRead {
    root: PathBuf,
    canonical_root: PathBuf,
}

impl OsRead {
    pub fn new(root: PathBuf) -> Self {
        let canonical_root = std::fs::canonicalize(&root).unwrap_or_else(|_| root.clone());
        Self {
            root,
            canonical_root,
        }
    }

    async fn resolve(&self, path: &Path) -> Result<PathBuf, PrimitiveError> {
        let requested = path.display().to_string();
        let path = resolve_within(&self.root, path)
            .ok_or_else(|| PrimitiveError::Escaped(requested.clone()))?;
        let path = tokio::fs::canonicalize(&path).await?;
        if !path.starts_with(&self.canonical_root) {
            return Err(PrimitiveError::Escaped(requested));
        }
        Ok(path)
    }

    async fn retrieve(
        &self,
        requested: &Path,
        offset: usize,
        limit: Option<usize>,
        column: usize,
    ) -> Result<ReadOutput, PrimitiveError> {
        let path = self.resolve(requested).await?;
        let metadata = tokio::fs::metadata(&path).await?;

        if metadata.is_dir() {
            let mut entries = tokio::fs::read_dir(&path).await?;
            let mut items = Vec::new();
            while let Some(entry) = entries.next_entry().await? {
                let file_type = entry.file_type().await?;
                items.push(DirEntry {
                    name: entry.file_name().to_string_lossy().to_string(),
                    is_dir: file_type.is_dir(),
                });
            }
            items.sort_by(|a, b| a.name.cmp(&b.name));
            return Ok(ReadOutput::Directory { entries: items });
        }

        let file = tokio::fs::File::open(&path).await?;
        let reader = BufReader::new(file);
        let mut lines = reader.lines();
        let requested_limit = limit;
        let limit = requested_limit.unwrap_or(MAX_READ_LINES);
        let mut selected = Vec::new();
        let mut index = 0usize;
        let mut truncated = false;

        while let Some(line) = lines.next_line().await? {
            if index < offset {
                index += 1;
                continue;
            }
            if selected.len() >= limit {
                truncated = requested_limit.is_none();
                break;
            }
            let line = if selected.is_empty() && column > 0 {
                line.chars().skip(column).collect()
            } else {
                line
            };
            selected.push(line);
            index += 1;
        }

        Ok(ReadOutput::Text {
            content: selected.join("\n"),
            truncated,
        })
    }
}

#[async_trait]
impl Primitive for OsRead {
    fn capability(&self) -> Capability {
        Capability::Read
    }

    async fn invoke(&self, request: PrimitiveRequest) -> Result<PrimitiveOutput, PrimitiveError> {
        let PrimitiveRequest::Read(request) = request else {
            return Err(PrimitiveError::Unsupported(
                "read primitive received a non-read request".to_string(),
            ));
        };

        let output = match request.action {
            ReadAction::Retrieve {
                offset,
                limit,
                column,
            } => self.retrieve(&request.path, offset, limit, column).await?,
            ReadAction::Discover(query) => {
                let root = self.resolve(&request.path).await?;
                discover::discover(&root, &self.canonical_root, &query, &request.cancel).await?
            }
            ReadAction::Inspect => {
                let path = self.resolve(&request.path).await?;
                inspect::inspect(&path).await?
            }
            _ => {
                return Err(PrimitiveError::Unsupported(
                    "search is served by a search engine".to_string(),
                ));
            }
        };

        Ok(PrimitiveOutput::Read(output))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aix_core::primitive::ReadRequest;

    async fn read(reader: &OsRead, request: ReadRequest) -> Result<ReadOutput, PrimitiveError> {
        match reader.invoke(PrimitiveRequest::Read(request)).await? {
            PrimitiveOutput::Read(output) => Ok(output),
            _ => panic!("unexpected primitive output"),
        }
    }

    fn retrieve(path: &str) -> ReadRequest {
        ReadRequest::retrieve(path)
    }

    #[tokio::test]
    async fn reads_a_slice_of_a_file() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("a.txt"), "l1\nl2\nl3\n")
            .await
            .unwrap();
        let reader = OsRead::new(dir.path().to_path_buf());
        let output = read(&reader, retrieve("a.txt").window(1, Some(1), 0))
            .await
            .unwrap();
        match output {
            ReadOutput::Text { content, truncated } => {
                assert_eq!(content, "l2");
                assert!(!truncated);
            }
            _ => panic!("expected text output"),
        }
    }

    #[tokio::test]
    async fn lists_a_directory() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("b.txt"), "b")
            .await
            .unwrap();
        tokio::fs::write(dir.path().join("a.txt"), "a")
            .await
            .unwrap();
        let reader = OsRead::new(dir.path().to_path_buf());
        match read(&reader, retrieve(".")).await.unwrap() {
            ReadOutput::Directory { entries } => {
                assert_eq!(entries[0].name, "a.txt");
                assert!(entries.iter().all(|entry| !entry.is_dir));
            }
            _ => panic!("expected directory output"),
        }
    }

    #[tokio::test]
    async fn reads_from_line_and_column() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("a.txt"), "hello\nworld\n")
            .await
            .unwrap();
        let reader = OsRead::new(dir.path().to_path_buf());

        let output = read(&reader, retrieve("a.txt").window(0, Some(1), 2))
            .await
            .unwrap();
        match output {
            ReadOutput::Text { content, .. } => assert_eq!(content, "llo"),
            _ => panic!("expected text output"),
        }

        let output = read(&reader, retrieve("a.txt").window(1, Some(1), 2))
            .await
            .unwrap();
        match output {
            ReadOutput::Text { content, .. } => assert_eq!(content, "rld"),
            _ => panic!("expected text output"),
        }
    }

    #[tokio::test]
    async fn handles_empty_files_and_eof() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("empty.txt"), "")
            .await
            .unwrap();
        let reader = OsRead::new(dir.path().to_path_buf());

        match read(&reader, retrieve("empty.txt")).await.unwrap() {
            ReadOutput::Text { content, .. } => assert!(content.is_empty()),
            _ => panic!("expected text output"),
        }

        let output = read(&reader, retrieve("empty.txt").window(10, None, 0))
            .await
            .unwrap();
        match output {
            ReadOutput::Text { content, .. } => assert!(content.is_empty()),
            _ => panic!("expected text output"),
        }
    }

    #[tokio::test]
    async fn handles_crlf_and_missing_trailing_newline() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("crlf.txt"), "a\r\nb\r\n")
            .await
            .unwrap();
        let reader = OsRead::new(dir.path().to_path_buf());
        match read(&reader, retrieve("crlf.txt")).await.unwrap() {
            ReadOutput::Text { content, .. } => assert_eq!(content, "a\nb"),
            _ => panic!("expected text output"),
        }

        tokio::fs::write(dir.path().join("no-newline.txt"), "a\nb")
            .await
            .unwrap();
        match read(&reader, retrieve("no-newline.txt")).await.unwrap() {
            ReadOutput::Text { content, .. } => assert_eq!(content, "a\nb"),
            _ => panic!("expected text output"),
        }
    }

    #[tokio::test]
    async fn truncates_long_files() {
        let dir = tempfile::tempdir().unwrap();
        let content = (0..MAX_READ_LINES + 5)
            .map(|index| format!("line{index}"))
            .collect::<Vec<_>>()
            .join("\n");
        tokio::fs::write(dir.path().join("big.txt"), content)
            .await
            .unwrap();
        let reader = OsRead::new(dir.path().to_path_buf());
        match read(&reader, retrieve("big.txt")).await.unwrap() {
            ReadOutput::Text { content, truncated } => {
                assert!(truncated);
                assert_eq!(content.lines().count(), MAX_READ_LINES);
            }
            _ => panic!("expected text output"),
        }
    }

    #[tokio::test]
    async fn explicit_limit_can_exceed_default_cap() {
        let dir = tempfile::tempdir().unwrap();
        let content = (0..MAX_READ_LINES + 5)
            .map(|index| format!("line{index}"))
            .collect::<Vec<_>>()
            .join("\n");
        tokio::fs::write(dir.path().join("big.txt"), content)
            .await
            .unwrap();
        let reader = OsRead::new(dir.path().to_path_buf());
        match read(
            &reader,
            retrieve("big.txt").window(0, Some(MAX_READ_LINES + 5), 0),
        )
        .await
        .unwrap()
        {
            ReadOutput::Text { content, truncated } => {
                assert!(!truncated);
                assert_eq!(content.lines().count(), MAX_READ_LINES + 5);
            }
            _ => panic!("expected text output"),
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn rejects_symlink_escape() {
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

        let reader = OsRead::new(dir.path().to_path_buf());
        let result = read(&reader, retrieve("link.txt")).await;
        assert!(matches!(result, Err(PrimitiveError::Escaped(_))));
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn rejects_symlink_escape_windows() {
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

        let reader = OsRead::new(dir.path().to_path_buf());
        let result = read(&reader, retrieve("link.txt")).await;
        assert!(matches!(result, Err(PrimitiveError::Escaped(_))));
    }
}
