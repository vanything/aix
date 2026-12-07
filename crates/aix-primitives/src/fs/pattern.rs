use globset::{Glob, GlobBuilder, GlobSet, GlobSetBuilder};

use aix_core::primitive::PrimitiveError;

#[derive(Debug, Clone)]
pub struct PathPatterns {
    names: GlobSet,
    paths: GlobSet,
}

impl PathPatterns {
    pub fn new(patterns: &[String]) -> Result<Self, PrimitiveError> {
        let mut names = GlobSetBuilder::new();
        let mut paths = GlobSetBuilder::new();
        for pattern in patterns {
            if pattern.contains('/') {
                let glob = GlobBuilder::new(pattern)
                    .literal_separator(true)
                    .build()
                    .map_err(|error| invalid(pattern, &error))?;
                paths.add(glob);
            } else {
                let glob = Glob::new(pattern).map_err(|error| invalid(pattern, &error))?;
                names.add(glob);
            }
        }
        Ok(Self {
            names: names.build().map_err(|error| invalid("", &error))?,
            paths: paths.build().map_err(|error| invalid("", &error))?,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty() && self.paths.is_empty()
    }

    pub fn is_match(&self, path: &str) -> bool {
        let name = path.rsplit('/').next().unwrap_or(path);
        self.paths.is_match(path) || self.names.is_match(name)
    }
}

fn invalid(pattern: &str, error: &globset::Error) -> PrimitiveError {
    PrimitiveError::Failed(format!("invalid glob `{pattern}`: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patterns(patterns: &[&str]) -> PathPatterns {
        PathPatterns::new(
            &patterns
                .iter()
                .map(|item| item.to_string())
                .collect::<Vec<_>>(),
        )
        .unwrap()
    }

    #[test]
    fn bare_names_match_at_any_depth() {
        let set = patterns(&["*.rs"]);
        assert!(set.is_match("main.rs"));
        assert!(set.is_match("src/main.rs"));
        assert!(set.is_match("src/a/b/main.rs"));
        assert!(!set.is_match("src/main.txt"));
        assert!(!set.is_match("src/main.rs.bak"));
    }

    #[test]
    fn path_patterns_respect_separators() {
        let set = patterns(&["src/*.rs"]);
        assert!(set.is_match("src/main.rs"));
        assert!(!set.is_match("src/nested/main.rs"));
        assert!(!set.is_match("main.rs"));
    }

    #[test]
    fn double_star_crosses_directories() {
        let set = patterns(&["src/**/*.rs"]);
        assert!(set.is_match("src/main.rs"));
        assert!(set.is_match("src/nested/main.rs"));
        assert!(!set.is_match("other/main.rs"));
    }

    #[test]
    fn empty_sets_match_nothing() {
        let set = patterns(&[]);
        assert!(set.is_empty());
        assert!(!set.is_match("main.rs"));
    }

    #[test]
    fn invalid_patterns_are_rejected() {
        let result = PathPatterns::new(&["[".to_string()]);
        assert!(matches!(result, Err(PrimitiveError::Failed(_))));
    }
}
