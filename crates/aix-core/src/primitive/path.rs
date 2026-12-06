use std::path::{Component, Path, PathBuf};

pub fn normalize_path(path: &Path) -> PathBuf {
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

pub fn resolve_within(base: &Path, requested: &Path) -> Option<PathBuf> {
    let base = if base.is_absolute() {
        base.to_path_buf()
    } else {
        std::env::current_dir().ok()?.join(base)
    };
    let joined = if requested.is_absolute() {
        requested.to_path_buf()
    } else {
        base.join(requested)
    };
    let base = normalize_path(&base);
    let candidate = normalize_path(&joined);
    candidate.starts_with(&base).then_some(candidate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_paths_inside_base() {
        let base = std::env::temp_dir();
        let resolved = resolve_within(&base, Path::new("file.txt")).unwrap();
        assert!(resolved.ends_with("file.txt"));
    }

    #[test]
    fn rejects_parent_escape() {
        let base = std::env::temp_dir().join("aix-primitive-base");
        assert!(resolve_within(&base, Path::new("../outside.txt")).is_none());
    }
}
