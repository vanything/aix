use std::fmt;
use std::path::{Path, PathBuf};

use async_trait::async_trait;

use super::error::PrimitiveError;
use super::request::SearchQuery;
use super::response::{FileCount, SearchMatch};
use crate::cancel::CancelToken;

pub const DEFAULT_SEARCH_LIMIT: usize = 100;
pub const DEFAULT_MAX_MATCHES_PER_FILE: usize = 100;
pub const MAX_SEARCH_RESULTS: usize = 1000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum SearchKind {
    #[default]
    Text,
    Regex,
    Symbol,
    Semantic,
    Relation,
}

impl fmt::Display for SearchKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            SearchKind::Text => "text",
            SearchKind::Regex => "regex",
            SearchKind::Symbol => "symbol",
            SearchKind::Semantic => "semantic",
            SearchKind::Relation => "relation",
        };
        f.write_str(name)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum SearchMode {
    #[default]
    Matches,
    Files,
    Count,
}

impl fmt::Display for SearchMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            SearchMode::Matches => "matches",
            SearchMode::Files => "files",
            SearchMode::Count => "count",
        };
        f.write_str(name)
    }
}

#[derive(Debug, Clone, Default)]
pub struct SearchReport {
    pub matches: Vec<SearchMatch>,
    pub files: Vec<PathBuf>,
    pub counts: Vec<FileCount>,
    pub truncated: bool,
}

#[async_trait]
pub trait SearchEngine: Send + Sync {
    fn supports(&self, kind: SearchKind) -> bool;
    async fn search(
        &self,
        path: &Path,
        query: &SearchQuery,
        cancel: CancelToken,
    ) -> Result<SearchReport, PrimitiveError>;
}

pub trait Ranker: Send + Sync {
    fn rank(&self, matches: &mut Vec<SearchMatch>, limit: usize);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_display_as_lowercase_names() {
        assert_eq!(SearchMode::Matches.to_string(), "matches");
        assert_eq!(SearchMode::Files.to_string(), "files");
        assert_eq!(SearchMode::Count.to_string(), "count");
    }
}
