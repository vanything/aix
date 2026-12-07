use std::path::Path;
use std::sync::{Arc, Mutex};

use ignore::WalkState;

use aix_core::cancel::CancelToken;
use aix_core::primitive::{DiscoverQuery, PrimitiveError, ReadOutput};

use crate::fs::pattern::PathPatterns;
use crate::fs::types;
use crate::fs::walk::{self, WalkOptions};

pub const MAX_DISCOVER_RESULTS: usize = 1000;

pub async fn discover(
    root: &Path,
    workspace: &Path,
    query: &DiscoverQuery,
    cancel: &CancelToken,
) -> Result<ReadOutput, PrimitiveError> {
    let matcher = PathPatterns::new(std::slice::from_ref(&query.pattern))?;
    let types = PathPatterns::new(&types::globs_for(&query.types)?)?;
    let excluded_types = PathPatterns::new(&types::globs_for(&query.exclude_types)?)?;
    let options = WalkOptions {
        no_ignore: query.no_ignore,
        follow: query.follow,
        max_depth: query.max_depth,
        max_file_size: query.max_file_size,
    };
    let follow = query.follow;
    let root = root.to_path_buf();
    let workspace = workspace.to_path_buf();
    let cancel = cancel.clone();
    let cancel_check = cancel.clone();

    let paths = tokio::task::spawn_blocking(move || {
        let results: Arc<Mutex<Vec<String>>> = Arc::default();
        let collector = results.clone();
        let builder = walk::builder(&root, &options);
        builder.build_parallel().run(|| {
            let collector = collector.clone();
            let workspace = workspace.clone();
            let matcher = matcher.clone();
            let types = types.clone();
            let excluded_types = excluded_types.clone();
            let cancel = cancel.clone();
            Box::new(move |entry| {
                if cancel.is_cancelled() {
                    return WalkState::Quit;
                }
                let Ok(entry) = entry else {
                    return WalkState::Continue;
                };
                let Some(file_type) = entry.file_type() else {
                    return WalkState::Continue;
                };
                if file_type.is_dir() {
                    return walk::skip_directory(&entry);
                }
                if !file_type.is_file() {
                    return WalkState::Continue;
                }
                let Some(relative) = walk::relative(entry.path(), &workspace) else {
                    return WalkState::Continue;
                };
                if !types.is_empty() && !types.is_match(&relative) {
                    return WalkState::Continue;
                }
                if !excluded_types.is_empty() && excluded_types.is_match(&relative) {
                    return WalkState::Continue;
                }
                if !matcher.is_match(&relative) {
                    return WalkState::Continue;
                }
                if follow && !walk::within_workspace(entry.path(), &workspace) {
                    return WalkState::Continue;
                }
                let mut results = collector.lock().unwrap();
                if results.len() >= MAX_DISCOVER_RESULTS {
                    return WalkState::Quit;
                }
                results.push(relative);
                WalkState::Continue
            })
        });

        let mut paths = std::mem::take(&mut *results.lock().unwrap());
        paths.sort();
        let truncated = paths.len() >= MAX_DISCOVER_RESULTS;
        (paths, truncated)
    })
    .await
    .map_err(|error| PrimitiveError::Failed(error.to_string()))?;

    if cancel_check.is_cancelled() {
        return Err(PrimitiveError::Cancelled);
    }

    let (paths, truncated) = paths;
    Ok(ReadOutput::Paths {
        paths: paths.into_iter().map(Into::into).collect(),
        truncated,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::read::OsRead;
    use aix_core::primitive::{
        DiscoverQuery, Primitive, PrimitiveOutput, PrimitiveRequest, ReadRequest,
    };
    use std::path::PathBuf;

    fn query(pattern: &str, max_depth: Option<usize>) -> DiscoverQuery {
        DiscoverQuery {
            pattern: pattern.to_string(),
            max_depth,
            ..DiscoverQuery::default()
        }
    }

    async fn discover_paths(dir: &Path, root: &str, query: DiscoverQuery) -> (Vec<String>, bool) {
        let reader = OsRead::new(dir.to_path_buf());
        let output = reader
            .invoke(PrimitiveRequest::Read(ReadRequest::discover(
                PathBuf::from(root),
                query,
            )))
            .await
            .unwrap();
        match output {
            PrimitiveOutput::Read(ReadOutput::Paths { paths, truncated }) => (
                paths
                    .into_iter()
                    .map(|path| path.to_string_lossy().to_string())
                    .collect(),
                truncated,
            ),
            _ => panic!("expected paths"),
        }
    }

    fn workspace() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("src/nested")).unwrap();
        std::fs::create_dir_all(dir.path().join("ignored")).unwrap();
        std::fs::create_dir_all(dir.path().join(".github/workflows")).unwrap();
        std::fs::create_dir_all(dir.path().join(".git/objects")).unwrap();
        std::fs::write(dir.path().join("src/main.rs"), "fn main() {}").unwrap();
        std::fs::write(dir.path().join("src/nested/lib.rs"), "fn lib() {}").unwrap();
        std::fs::write(dir.path().join("src/main.txt"), "text").unwrap();
        std::fs::write(dir.path().join("ignored/skip.rs"), "fn skip() {}").unwrap();
        std::fs::write(dir.path().join(".github/workflows/ci.yml"), "on: push").unwrap();
        std::fs::write(dir.path().join(".git/objects/obj"), "noise").unwrap();
        std::fs::write(dir.path().join(".gitignore"), "ignored/\n").unwrap();
        dir
    }

    #[tokio::test]
    async fn finds_files_by_name_and_honors_ignores() {
        let dir = workspace();
        let (paths, truncated) = discover_paths(dir.path(), ".", query("*.rs", None)).await;
        assert_eq!(paths, ["src/main.rs", "src/nested/lib.rs"]);
        assert!(!truncated);
    }

    #[tokio::test]
    async fn includes_hidden_directories_but_never_git() {
        let dir = workspace();
        let (paths, _) = discover_paths(dir.path(), ".", query("**/*.yml", None)).await;
        assert_eq!(paths, [".github/workflows/ci.yml"]);

        let (paths, _) = discover_paths(dir.path(), ".", query("*", None)).await;
        assert!(paths.iter().all(|path| !path.starts_with(".git/")));
    }

    #[tokio::test]
    async fn reports_paths_relative_to_the_workspace() {
        let dir = workspace();
        let (paths, _) = discover_paths(dir.path(), "src", query("*.rs", None)).await;
        assert_eq!(paths, ["src/main.rs", "src/nested/lib.rs"]);
    }

    #[tokio::test]
    async fn respects_max_depth() {
        let dir = workspace();
        let (paths, _) = discover_paths(dir.path(), ".", query("*.rs", Some(2))).await;
        assert_eq!(paths, ["src/main.rs"]);
    }

    #[tokio::test]
    async fn filters_by_file_type() {
        let dir = workspace();
        let mut types = query("*", None);
        types.types = vec!["rust".to_string()];
        let (paths, _) = discover_paths(dir.path(), ".", types).await;
        assert_eq!(paths, ["src/main.rs", "src/nested/lib.rs"]);
    }

    #[tokio::test]
    async fn searches_ignored_files_when_requested() {
        let dir = workspace();
        let mut strict = query("*.rs", None);
        strict.no_ignore = true;
        let (paths, _) = discover_paths(dir.path(), ".", strict).await;
        assert!(paths.contains(&"ignored/skip.rs".to_string()));
    }

    #[tokio::test]
    async fn rejects_unknown_file_types() {
        let dir = workspace();
        let mut invalid = query("*.rs", None);
        invalid.types = vec!["nonsense".to_string()];
        let reader = OsRead::new(dir.path().to_path_buf());
        let result = reader
            .invoke(PrimitiveRequest::Read(ReadRequest::discover(".", invalid)))
            .await;
        assert!(matches!(result, Err(PrimitiveError::Failed(_))));
    }

    #[tokio::test]
    async fn rejects_paths_outside_the_workspace() {
        let dir = workspace();
        let reader = OsRead::new(dir.path().to_path_buf());
        let result = reader
            .invoke(PrimitiveRequest::Read(ReadRequest::discover(
                "../",
                query("*.rs", None),
            )))
            .await;
        assert!(matches!(result, Err(PrimitiveError::Escaped(_))));
    }

    #[tokio::test]
    async fn observes_cancellation() {
        let dir = workspace();
        let reader = OsRead::new(dir.path().to_path_buf());
        let cancel = aix_core::cancel::CancelToken::new();
        cancel.cancel();
        let result = reader
            .invoke(PrimitiveRequest::Read(
                ReadRequest::discover(".", query("*.rs", None)).with_cancel(cancel),
            ))
            .await;
        assert!(matches!(result, Err(PrimitiveError::Cancelled)));
    }
}
