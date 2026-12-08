use std::path::Path;

pub fn project_key(path: &Path) -> String {
    let text = path.to_string_lossy();
    let text: &str = text.strip_prefix(r"\\?\").unwrap_or(&text);
    if cfg!(windows) {
        text.to_lowercase()
    } else {
        text.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_unix_paths_verbatim() {
        let key = project_key(Path::new("/Work/Rs/Aix"));
        if cfg!(windows) {
            assert_eq!(key, "/work/rs/aix");
        } else {
            assert_eq!(key, "/Work/Rs/Aix");
        }
    }

    #[test]
    fn strips_the_verbatim_prefix() {
        let key = project_key(Path::new(r"\\?\D:\Work\Aix"));
        if cfg!(windows) {
            assert_eq!(key, r"d:\work\aix");
        } else {
            assert_eq!(key, r"\\?\D:\Work\Aix");
        }
    }

    #[cfg(windows)]
    #[test]
    fn matches_paths_that_differ_in_case() {
        assert_eq!(
            project_key(Path::new(r"D:\Work\Aix")),
            project_key(Path::new(r"d:\work\aix"))
        );
    }
}
