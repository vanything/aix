use std::path::Path;

use std::path::{Component, PathBuf};

use aix_core::tool::ToolError;

pub fn resolve_within(base: &Path, requested: &str) -> Result<PathBuf, ToolError> {
    let base = if base.is_absolute() {
        base.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(base)
    };
    let requested = Path::new(requested);
    let joined = if requested.is_absolute() {
        requested.to_path_buf()
    } else {
        base.join(requested)
    };
    let base = normalize(&base);
    let candidate = normalize(&joined);
    if candidate.starts_with(&base) {
        Ok(candidate)
    } else {
        Err(ToolError::Failed(format!(
            "path escapes workspace: {}",
            candidate.display()
        )))
    }
}

fn normalize(path: &Path) -> PathBuf {
    let mut output = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                output.pop();
            }
            Component::CurDir => {}
            other => output.push(other.as_os_str()),
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_paths_inside_base() {
        let base = std::env::temp_dir();
        let resolved = resolve_within(&base, "file.txt").unwrap();
        assert!(resolved.ends_with("file.txt"));
    }

    #[test]
    fn rejects_parent_escape() {
        let base = std::env::temp_dir().join("aix-guard-base");
        assert!(resolve_within(&base, "../outside.txt").is_err());
    }
}
