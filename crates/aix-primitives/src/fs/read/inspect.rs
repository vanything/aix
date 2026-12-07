use std::path::Path;

use aix_core::primitive::{PathKind, PathMetadata, PrimitiveError, ReadOutput};

pub async fn inspect(path: &Path) -> Result<ReadOutput, PrimitiveError> {
    let metadata = tokio::fs::metadata(path).await?;
    let kind = if metadata.is_dir() {
        PathKind::Directory
    } else if metadata.is_file() {
        PathKind::File
    } else {
        PathKind::Other
    };
    Ok(ReadOutput::Metadata(PathMetadata {
        kind,
        size: metadata.is_file().then_some(metadata.len()),
        modified: metadata.modified().ok(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::read::OsRead;
    use aix_core::primitive::{Primitive, PrimitiveRequest, ReadRequest};

    async fn inspect_output(dir: &Path, path: &str) -> ReadOutput {
        let reader = OsRead::new(dir.to_path_buf());
        match reader
            .invoke(PrimitiveRequest::Read(ReadRequest::inspect(path)))
            .await
            .unwrap()
        {
            aix_core::primitive::PrimitiveOutput::Read(output) => output,
            _ => panic!("expected read output"),
        }
    }

    #[tokio::test]
    async fn reports_file_metadata() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("a.txt"), "hello")
            .await
            .unwrap();
        match inspect_output(dir.path(), "a.txt").await {
            ReadOutput::Metadata(metadata) => {
                assert_eq!(metadata.kind, PathKind::File);
                assert_eq!(metadata.size, Some(5));
                assert!(metadata.modified.is_some());
            }
            _ => panic!("expected metadata"),
        }
    }

    #[tokio::test]
    async fn reports_directory_metadata() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::create_dir_all(dir.path().join("src"))
            .await
            .unwrap();
        match inspect_output(dir.path(), "src").await {
            ReadOutput::Metadata(metadata) => {
                assert_eq!(metadata.kind, PathKind::Directory);
                assert_eq!(metadata.size, None);
            }
            _ => panic!("expected metadata"),
        }
    }

    #[tokio::test]
    async fn reports_missing_paths_as_io_errors() {
        let dir = tempfile::tempdir().unwrap();
        let reader = OsRead::new(dir.path().to_path_buf());
        let result = reader
            .invoke(PrimitiveRequest::Read(ReadRequest::inspect("missing.txt")))
            .await;
        assert!(matches!(
            result,
            Err(aix_core::primitive::PrimitiveError::Io(_))
        ));
    }
}
