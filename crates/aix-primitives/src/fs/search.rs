use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use grep_matcher::Matcher;
use grep_regex::{RegexMatcher, RegexMatcherBuilder};
use grep_searcher::{
    BinaryDetection, Encoding, Searcher, SearcherBuilder, Sink, SinkContext, SinkContextKind,
    SinkMatch,
};
use ignore::WalkState;

use aix_core::cancel::CancelToken;
use aix_core::primitive::{
    ContextLine, FileCount, MAX_SEARCH_RESULTS, PrimitiveError, SearchEngine, SearchKind,
    SearchMatch, SearchMode, SearchQuery, SearchReport, resolve_within,
};

use crate::fs::pattern::PathPatterns;
use crate::fs::types;
use crate::fs::walk::{self, WalkOptions};

const PREVIEW_CHARS: usize = 200;

pub struct FsSearch {
    root: PathBuf,
    canonical_root: PathBuf,
}

impl FsSearch {
    pub fn new(root: PathBuf) -> Self {
        let canonical_root = std::fs::canonicalize(&root).unwrap_or_else(|_| root.clone());
        Self {
            root,
            canonical_root,
        }
    }
}

#[derive(Default)]
struct ReportState {
    matches: Vec<SearchMatch>,
    files: Vec<PathBuf>,
    counts: Vec<FileCount>,
    truncated: bool,
}

#[async_trait]
impl SearchEngine for FsSearch {
    fn supports(&self, kind: SearchKind) -> bool {
        matches!(kind, SearchKind::Text | SearchKind::Regex)
    }

    async fn search(
        &self,
        path: &Path,
        query: &SearchQuery,
        cancel: CancelToken,
    ) -> Result<SearchReport, PrimitiveError> {
        if query.pattern.is_empty() {
            return Err(PrimitiveError::Failed(
                "search pattern must not be empty".to_string(),
            ));
        }
        if cancel.is_cancelled() {
            return Err(PrimitiveError::Cancelled);
        }

        let requested = path.display().to_string();
        let root = resolve_within(&self.root, path)
            .ok_or_else(|| PrimitiveError::Escaped(requested.clone()))?;
        let root = tokio::fs::canonicalize(&root).await?;
        if !root.starts_with(&self.canonical_root) {
            return Err(PrimitiveError::Escaped(requested));
        }

        let matcher = Arc::new(build_matcher(query)?);
        let include = Arc::new(PathPatterns::new(&query.scope.include)?);
        let exclude = Arc::new(PathPatterns::new(&query.scope.exclude)?);
        let types = Arc::new(PathPatterns::new(&types::globs_for(&query.scope.types)?)?);
        let excluded_types = Arc::new(PathPatterns::new(&types::globs_for(
            &query.scope.exclude_types,
        )?)?);
        let searcher = build_searcher(query)?;
        let options = WalkOptions {
            no_ignore: query.no_ignore,
            follow: query.follow,
            max_depth: query.max_depth,
            max_file_size: query.max_file_size,
        };
        let follow = query.follow;
        let mode = query.mode;
        let only_matching = query.only_matching;
        let multiline = query.multiline;
        let invert = query.invert;
        let per_file = query.effective_max_matches_per_file();
        let workspace = self.canonical_root.clone();
        let cancel_check = cancel.clone();

        let (matches, mut files, mut counts, truncated) = tokio::task::spawn_blocking(move || {
            let budget = Arc::new(AtomicUsize::new(MAX_SEARCH_RESULTS));
            let state: Arc<Mutex<ReportState>> = Arc::default();
            let capped = Arc::new(AtomicBool::new(false));

            walk::builder(&root, &options).build_parallel().run(|| {
                let mut searcher = searcher.clone();
                let matcher = matcher.clone();
                let include = include.clone();
                let exclude = exclude.clone();
                let types = types.clone();
                let excluded_types = excluded_types.clone();
                let budget = budget.clone();
                let state = state.clone();
                let capped = capped.clone();
                let cancel = cancel.clone();
                let workspace = workspace.clone();
                Box::new(move |entry| {
                    if cancel.is_cancelled() || budget.load(Ordering::Relaxed) == 0 {
                        capped.store(true, Ordering::SeqCst);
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
                    if !include.is_empty() && !include.is_match(&relative) {
                        return WalkState::Continue;
                    }
                    if !exclude.is_empty() && exclude.is_match(&relative) {
                        return WalkState::Continue;
                    }
                    if follow && !walk::within_workspace(entry.path(), &workspace) {
                        return WalkState::Continue;
                    }

                    let mut sink = MatchSink::new(MatchSinkConfig {
                        matcher: matcher.as_ref(),
                        path: &relative,
                        mode,
                        only_matching,
                        multiline,
                        invert,
                        per_file,
                        state: &state,
                        capped: &capped,
                        budget: &budget,
                    });
                    let _ = searcher.search_path(matcher.as_ref(), entry.path(), &mut sink);
                    sink.finish();
                    WalkState::Continue
                })
            });

            let mut state = std::mem::take(&mut *state.lock().unwrap());
            state.truncated |= capped.load(Ordering::SeqCst);
            (state.matches, state.files, state.counts, state.truncated)
        })
        .await
        .map_err(|error| PrimitiveError::Failed(error.to_string()))?;

        if cancel_check.is_cancelled() {
            return Err(PrimitiveError::Cancelled);
        }
        files.sort();
        counts.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(SearchReport {
            matches,
            files,
            counts,
            truncated,
        })
    }
}

fn build_matcher(query: &SearchQuery) -> Result<RegexMatcher, PrimitiveError> {
    let base = match query.kind {
        SearchKind::Regex => query.pattern.clone(),
        _ => regex::escape(&query.pattern),
    };
    let mut pattern = base;
    if query.whole_word {
        pattern = format!(r"\b(?:{pattern})\b");
    }
    if query.line_regexp {
        pattern = format!("^(?:{pattern})$");
    }

    let mut builder = RegexMatcherBuilder::new();
    builder
        .multi_line(query.line_regexp || query.multiline)
        .case_smart(query.smart_case)
        .case_insensitive(!query.case_sensitive && !query.smart_case);
    builder.build(&pattern).map_err(|error| {
        PrimitiveError::Failed(format!("invalid pattern `{}`: {error}", query.pattern))
    })
}

fn build_searcher(query: &SearchQuery) -> Result<Searcher, PrimitiveError> {
    let mut builder = SearcherBuilder::new();
    builder
        .binary_detection(BinaryDetection::quit(b'\x00'))
        .line_number(true)
        .invert_match(query.invert)
        .multi_line(query.multiline)
        .before_context(query.context_before)
        .after_context(query.context_after)
        .max_matches(Some(query.effective_max_matches_per_file() as u64));
    if let Some(label) = &query.encoding {
        let encoding = Encoding::new(label).map_err(|error| {
            PrimitiveError::Failed(format!("unknown encoding `{label}`: {error}"))
        })?;
        builder.encoding(Some(encoding));
    }
    Ok(builder.build())
}

fn text_of(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .trim_end_matches(['\r', '\n'])
        .to_string()
}

fn preview_of(bytes: &[u8]) -> String {
    text_of(bytes).trim().chars().take(PREVIEW_CHARS).collect()
}

fn escaped_of(bytes: &[u8]) -> String {
    let value = String::from_utf8_lossy(bytes).replace("\r\n", "\n");
    value
        .trim_end_matches('\n')
        .replace('\n', "\\n")
        .chars()
        .take(PREVIEW_CHARS)
        .collect()
}

fn column_of(bytes: &[u8], start: usize) -> usize {
    let prefix = &bytes[..start.min(bytes.len())];
    let line_start = prefix
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map(|index| index + 1)
        .unwrap_or(0);
    String::from_utf8_lossy(&prefix[line_start..])
        .chars()
        .count()
        + 1
}

fn occurrences<M: Matcher>(matcher: &M, bytes: &[u8]) -> Result<Vec<(usize, usize)>, io::Error> {
    let mut found = Vec::new();
    let mut at = 0;
    while at <= bytes.len() {
        let Some(found_at) = matcher
            .find_at(bytes, at)
            .map_err(|error| io::Error::other(error.to_string()))?
        else {
            break;
        };
        let (start, end) = (found_at.start(), found_at.end());
        found.push((start, end));
        at = if end > start { end } else { start + 1 };
        if found.len() >= MAX_SEARCH_RESULTS {
            break;
        }
    }
    Ok(found)
}

struct MatchSinkConfig<'a, M: Matcher> {
    matcher: &'a M,
    path: &'a str,
    mode: SearchMode,
    only_matching: bool,
    multiline: bool,
    invert: bool,
    per_file: usize,
    state: &'a Mutex<ReportState>,
    capped: &'a AtomicBool,
    budget: &'a AtomicUsize,
}

struct MatchSink<'a, M: Matcher> {
    matcher: &'a M,
    path: &'a str,
    mode: SearchMode,
    only_matching: bool,
    multiline: bool,
    invert: bool,
    per_file: usize,
    state: &'a Mutex<ReportState>,
    capped: &'a AtomicBool,
    budget: &'a AtomicUsize,
    pending: Vec<ContextLine>,
    current: Option<SearchMatch>,
    matches: Vec<SearchMatch>,
    count: usize,
    entries: usize,
}

impl<'a, M: Matcher> MatchSink<'a, M> {
    fn new(config: MatchSinkConfig<'a, M>) -> Self {
        Self {
            matcher: config.matcher,
            path: config.path,
            mode: config.mode,
            only_matching: config.only_matching,
            multiline: config.multiline,
            invert: config.invert,
            per_file: config.per_file,
            state: config.state,
            capped: config.capped,
            budget: config.budget,
            pending: Vec::new(),
            current: None,
            matches: Vec::new(),
            count: 0,
            entries: 0,
        }
    }

    fn finish(&mut self) {
        self.flush();
        if let Ok(mut state) = self.state.lock() {
            match self.mode {
                SearchMode::Files => {
                    if self.entries > 0 {
                        state.files.push(PathBuf::from(self.path));
                    }
                }
                SearchMode::Count => {
                    if self.count > 0 {
                        state.counts.push(FileCount {
                            path: PathBuf::from(self.path),
                            count: self.count,
                        });
                    }
                    if self.count >= self.per_file {
                        self.capped.store(true, Ordering::SeqCst);
                    }
                }
                SearchMode::Matches => {
                    if self.entries >= self.per_file {
                        self.capped.store(true, Ordering::SeqCst);
                    }
                    state.matches.append(&mut self.matches);
                }
                _ => {}
            }
        }
    }

    fn flush(&mut self) {
        if let Some(item) = self.current.take() {
            self.matches.push(item);
        }
    }

    fn claim(&self) -> bool {
        self.budget
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |remaining| {
                remaining.checked_sub(1)
            })
            .is_ok()
    }

    fn stop_on_cap(&self) -> bool {
        self.capped.store(true, Ordering::SeqCst);
        false
    }
}

impl<M: Matcher> Sink for MatchSink<'_, M> {
    type Error = io::Error;

    fn matched(&mut self, _searcher: &Searcher, mat: &SinkMatch<'_>) -> Result<bool, Self::Error> {
        let Some(line_number) = mat.line_number() else {
            return Ok(true);
        };
        let line = usize::try_from(line_number).unwrap_or(usize::MAX);

        match self.mode {
            SearchMode::Files => {
                if self.entries == 0 {
                    if !self.claim() {
                        return Ok(self.stop_on_cap());
                    }
                    self.entries = 1;
                }
                return Ok(false);
            }
            SearchMode::Count => {
                if !self.claim() {
                    return Ok(self.stop_on_cap());
                }
                self.count += 1;
                self.entries += 1;
                return Ok(self.count < self.per_file);
            }
            SearchMode::Matches => {}
            _ => {}
        }

        let bytes = mat.bytes();
        if self.only_matching && !self.invert {
            for (start, end) in occurrences(self.matcher, bytes).map_err(io::Error::other)? {
                if self.entries >= self.per_file || !self.claim() {
                    return Ok(self.stop_on_cap());
                }
                self.matches.push(SearchMatch {
                    path: PathBuf::from(self.path),
                    line,
                    column: column_of(bytes, start),
                    preview: escaped_of(&bytes[start..end]),
                    before: Vec::new(),
                    after: Vec::new(),
                    score: 0,
                });
                self.entries += 1;
            }
            return Ok(self.entries < self.per_file);
        }

        if self.entries >= self.per_file || !self.claim() {
            return Ok(self.stop_on_cap());
        }
        let column = match self
            .matcher
            .find_at(bytes, 0)
            .map_err(|error| io::Error::other(error.to_string()))?
        {
            Some(found) => column_of(bytes, found.start()),
            None => 1,
        };
        let preview = if self.multiline {
            escaped_of(bytes)
        } else {
            preview_of(bytes)
        };
        self.flush();
        let before = std::mem::take(&mut self.pending);
        self.current = Some(SearchMatch {
            path: PathBuf::from(self.path),
            line,
            column,
            preview,
            before,
            after: Vec::new(),
            score: 0,
        });
        self.entries += 1;
        Ok(true)
    }

    fn context(
        &mut self,
        _searcher: &Searcher,
        context: &SinkContext<'_>,
    ) -> Result<bool, Self::Error> {
        if self.mode != SearchMode::Matches || self.only_matching {
            return Ok(true);
        }
        let Some(line_number) = context.line_number() else {
            return Ok(true);
        };
        let line = ContextLine {
            line: usize::try_from(line_number).unwrap_or(usize::MAX),
            text: text_of(context.bytes()),
        };
        match context.kind() {
            SinkContextKind::Before => self.pending.push(line),
            SinkContextKind::After => {
                if let Some(current) = self.current.as_mut() {
                    current.after.push(line);
                }
            }
            SinkContextKind::Other => {}
        }
        Ok(true)
    }

    fn context_break(&mut self, _searcher: &Searcher) -> Result<bool, Self::Error> {
        self.flush();
        self.pending.clear();
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workspace() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("src/generated")).unwrap();
        std::fs::create_dir_all(dir.path().join("ignored")).unwrap();
        std::fs::create_dir_all(dir.path().join(".git")).unwrap();
        std::fs::write(
            dir.path().join("src/main.rs"),
            "fn main() {\n    let needle = 1;\n}\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("src/generated/out.rs"), "needle\n").unwrap();
        std::fs::write(dir.path().join("ignored/skip.rs"), "needle\n").unwrap();
        std::fs::write(dir.path().join(".git/config"), "needle\n").unwrap();
        std::fs::write(dir.path().join(".gitignore"), "ignored/\n").unwrap();
        dir
    }

    async fn search(dir: &Path, root: &str, query: SearchQuery) -> Vec<SearchMatch> {
        FsSearch::new(dir.to_path_buf())
            .search(Path::new(root), &query, CancelToken::new())
            .await
            .unwrap()
            .matches
    }

    async fn report(dir: &Path, root: &str, query: SearchQuery) -> SearchReport {
        FsSearch::new(dir.to_path_buf())
            .search(Path::new(root), &query, CancelToken::new())
            .await
            .unwrap()
    }

    fn lines(matches: &[SearchMatch]) -> Vec<usize> {
        matches.iter().map(|item| item.line).collect()
    }

    #[tokio::test]
    async fn finds_literal_matches_with_positions() {
        let dir = workspace();
        let matches = search(dir.path(), ".", SearchQuery::literal("needle")).await;
        assert_eq!(matches.len(), 2);
        let main = matches
            .iter()
            .find(|item| item.path == Path::new("src/main.rs"))
            .unwrap();
        assert_eq!(main.line, 2);
        assert_eq!(main.column, 9);
        assert_eq!(main.preview, "let needle = 1;");
    }

    #[tokio::test]
    async fn skips_git_and_ignored_directories() {
        let dir = workspace();
        let matches = search(dir.path(), ".", SearchQuery::literal("needle")).await;
        assert!(
            matches
                .iter()
                .all(|item| !item.path.starts_with("ignored") && !item.path.starts_with(".git"))
        );
    }

    #[tokio::test]
    async fn supports_regex_and_case_insensitive_search() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), "Hello World\n").unwrap();

        let sensitive = search(dir.path(), ".", SearchQuery::regex("hello")).await;
        assert!(sensitive.is_empty());

        let insensitive = search(
            dir.path(),
            ".",
            SearchQuery {
                case_sensitive: false,
                ..SearchQuery::regex("hello")
            },
        )
        .await;
        assert_eq!(insensitive.len(), 1);

        let smart = search(
            dir.path(),
            ".",
            SearchQuery {
                smart_case: true,
                ..SearchQuery::literal("hello")
            },
        )
        .await;
        assert_eq!(smart.len(), 1);
    }

    #[tokio::test]
    async fn smart_case_is_sensitive_when_the_pattern_has_uppercase() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), "Needle\nneedle\n").unwrap();
        let matches = search(
            dir.path(),
            ".",
            SearchQuery {
                smart_case: true,
                ..SearchQuery::literal("Needle")
            },
        )
        .await;
        assert_eq!(lines(&matches), [1]);
    }

    #[tokio::test]
    async fn literal_search_ignores_regex_metacharacters() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), "value = a.b(c) [x] * y\n").unwrap();
        let matches = search(dir.path(), ".", SearchQuery::literal("a.b(c) [x] *")).await;
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].column, 9);
    }

    #[tokio::test]
    async fn matches_only_whole_words() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), "cat\nscatter\ncat\n").unwrap();
        let matches = search(
            dir.path(),
            ".",
            SearchQuery {
                whole_word: true,
                ..SearchQuery::literal("cat")
            },
        )
        .await;
        assert_eq!(lines(&matches), [1, 3]);
    }

    #[tokio::test]
    async fn matches_only_whole_lines() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), "cat\ncatapult\ncat\n").unwrap();
        let loose = search(dir.path(), ".", SearchQuery::literal("cat")).await;
        assert_eq!(loose.len(), 3);
        let strict = search(
            dir.path(),
            ".",
            SearchQuery {
                line_regexp: true,
                ..SearchQuery::literal("cat")
            },
        )
        .await;
        assert_eq!(lines(&strict), [1, 3]);
    }

    #[tokio::test]
    async fn supports_only_matching_output() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), "foo bar foo\n").unwrap();
        let matches = search(
            dir.path(),
            ".",
            SearchQuery {
                only_matching: true,
                ..SearchQuery::literal("foo")
            },
        )
        .await;
        assert_eq!(matches.len(), 2);
        assert_eq!(matches[0].column, 1);
        assert_eq!(matches[0].preview, "foo");
        assert_eq!(matches[1].column, 9);
    }

    #[tokio::test]
    async fn supports_multiline_search() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.rs"), "alpha\nbeta\ngamma\n").unwrap();
        let matches = search(
            dir.path(),
            ".",
            SearchQuery {
                multiline: true,
                ..SearchQuery::regex("alpha\nbeta")
            },
        )
        .await;
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].line, 1);
        assert_eq!(matches[0].preview, "alpha\\nbeta");
    }

    #[tokio::test]
    async fn supports_forced_encodings() {
        let dir = tempfile::tempdir().unwrap();
        let mut bytes = Vec::new();
        for unit in "needle\n".encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        std::fs::write(dir.path().join("utf16.txt"), bytes).unwrap();

        let without = search(dir.path(), ".", SearchQuery::literal("needle")).await;
        assert!(without.is_empty());

        let with = search(
            dir.path(),
            ".",
            SearchQuery {
                encoding: Some("utf-16le".to_string()),
                ..SearchQuery::literal("needle")
            },
        )
        .await;
        assert_eq!(with.len(), 1);
    }

    #[tokio::test]
    async fn supports_inverted_matching() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), "alpha\nneedle\nbeta\n").unwrap();
        let matches = search(
            dir.path(),
            ".",
            SearchQuery {
                invert: true,
                ..SearchQuery::literal("needle")
            },
        )
        .await;
        assert_eq!(lines(&matches), [1, 3]);
        assert_eq!(matches[0].preview, "alpha");
    }

    #[tokio::test]
    async fn reports_files_with_matches() {
        let dir = workspace();
        let report = report(
            dir.path(),
            ".",
            SearchQuery {
                mode: SearchMode::Files,
                ..SearchQuery::literal("needle")
            },
        )
        .await;
        assert_eq!(
            report.files,
            [
                PathBuf::from("src/generated/out.rs"),
                PathBuf::from("src/main.rs")
            ]
        );
    }

    #[tokio::test]
    async fn reports_counts_per_file() {
        let dir = workspace();
        let report = report(
            dir.path(),
            ".",
            SearchQuery {
                mode: SearchMode::Count,
                ..SearchQuery::literal("needle")
            },
        )
        .await;
        let main = report
            .counts
            .iter()
            .find(|item| item.path == Path::new("src/main.rs"))
            .unwrap();
        assert_eq!(main.count, 1);
        assert_eq!(report.counts.len(), 2);
    }

    #[tokio::test]
    async fn collects_context_lines() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), "a\nb\nneedle\nd\ne\n").unwrap();
        let matches = search(
            dir.path(),
            ".",
            SearchQuery {
                context_before: 1,
                context_after: 1,
                ..SearchQuery::literal("needle")
            },
        )
        .await;
        assert_eq!(matches.len(), 1);
        let item = &matches[0];
        assert_eq!(item.before.len(), 1);
        assert_eq!(item.before[0].line, 2);
        assert_eq!(item.before[0].text, "b");
        assert_eq!(item.after.len(), 1);
        assert_eq!(item.after[0].line, 4);
        assert_eq!(item.after[0].text, "d");
    }

    #[tokio::test]
    async fn applies_include_and_exclude_scope() {
        let dir = workspace();
        let scoped = search(
            dir.path(),
            ".",
            SearchQuery {
                scope: aix_core::primitive::SearchScope {
                    include: vec!["src/**/*.rs".to_string()],
                    exclude: vec!["src/generated/**".to_string()],
                    ..aix_core::primitive::SearchScope::default()
                },
                ..SearchQuery::literal("needle")
            },
        )
        .await;
        assert_eq!(scoped.len(), 1);
        assert_eq!(scoped[0].path, PathBuf::from("src/main.rs"));
    }

    #[tokio::test]
    async fn filters_and_excludes_by_file_type() {
        let dir = workspace();
        let typed = search(
            dir.path(),
            ".",
            SearchQuery {
                scope: aix_core::primitive::SearchScope {
                    types: vec!["rust".to_string()],
                    ..aix_core::primitive::SearchScope::default()
                },
                ..SearchQuery::literal("needle")
            },
        )
        .await;
        assert_eq!(typed.len(), 2);

        let excluded = search(
            dir.path(),
            ".",
            SearchQuery {
                scope: aix_core::primitive::SearchScope {
                    exclude_types: vec!["rust".to_string()],
                    ..aix_core::primitive::SearchScope::default()
                },
                ..SearchQuery::literal("needle")
            },
        )
        .await;
        assert!(excluded.is_empty());
    }

    #[tokio::test]
    async fn rejects_unknown_file_types() {
        let dir = workspace();
        let result = FsSearch::new(dir.path().to_path_buf())
            .search(
                Path::new("."),
                &SearchQuery {
                    scope: aix_core::primitive::SearchScope {
                        types: vec!["nonsense".to_string()],
                        ..aix_core::primitive::SearchScope::default()
                    },
                    ..SearchQuery::literal("needle")
                },
                CancelToken::new(),
            )
            .await;
        assert!(matches!(result, Err(PrimitiveError::Failed(_))));
    }

    #[tokio::test]
    async fn searches_ignored_files_when_requested() {
        let dir = workspace();
        let matches = search(
            dir.path(),
            ".",
            SearchQuery {
                no_ignore: true,
                ..SearchQuery::literal("needle")
            },
        )
        .await;
        assert!(
            matches
                .iter()
                .any(|item| item.path == Path::new("ignored/skip.rs"))
        );
        assert!(matches.iter().all(|item| !item.path.starts_with(".git")));
    }

    #[tokio::test]
    async fn searches_a_single_file() {
        let dir = workspace();
        let matches = search(dir.path(), "src/main.rs", SearchQuery::literal("needle")).await;
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].path, PathBuf::from("src/main.rs"));
    }

    #[tokio::test]
    async fn respects_max_depth_and_file_size() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("top.rs"), "needle\n").unwrap();
        std::fs::write(dir.path().join("src/nested.rs"), "needle\n").unwrap();
        std::fs::write(dir.path().join("big.txt"), "needle\n".repeat(100)).unwrap();

        let shallow = search(
            dir.path(),
            ".",
            SearchQuery {
                max_depth: Some(1),
                max_file_size: Some(16),
                ..SearchQuery::literal("needle")
            },
        )
        .await;
        assert_eq!(shallow.len(), 1);
        assert_eq!(shallow[0].path, PathBuf::from("top.rs"));
    }

    #[tokio::test]
    async fn caps_matches_per_file() {
        let dir = tempfile::tempdir().unwrap();
        let content = (0..80)
            .map(|index| format!("needle {index}"))
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(dir.path().join("a.txt"), content).unwrap();
        let matches = search(
            dir.path(),
            ".",
            SearchQuery {
                max_matches_per_file: 10,
                ..SearchQuery::literal("needle")
            },
        )
        .await;
        assert_eq!(matches.len(), 10);
    }

    #[tokio::test]
    async fn skips_binary_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.bin"), b"\x00needle").unwrap();
        let matches = search(dir.path(), ".", SearchQuery::literal("needle")).await;
        assert!(matches.is_empty());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn follows_symlinks_only_inside_the_workspace() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("real.txt"), "needle\n").unwrap();
        std::fs::write(outside.path().join("secret.txt"), "needle\n").unwrap();
        std::os::unix::fs::symlink(dir.path().join("real.txt"), dir.path().join("link.txt"))
            .unwrap();
        std::os::unix::fs::symlink(
            outside.path().join("secret.txt"),
            dir.path().join("escape.txt"),
        )
        .unwrap();

        let matches = search(
            dir.path(),
            ".",
            SearchQuery {
                follow: true,
                ..SearchQuery::literal("needle")
            },
        )
        .await;
        let paths: Vec<&Path> = matches.iter().map(|item| item.path.as_path()).collect();
        assert!(paths.contains(&Path::new("link.txt")));
        assert!(!paths.contains(&Path::new("escape.txt")));
    }

    #[tokio::test]
    async fn rejects_paths_outside_the_workspace() {
        let dir = workspace();
        let result = FsSearch::new(dir.path().to_path_buf())
            .search(
                Path::new("../"),
                &SearchQuery::literal("x"),
                CancelToken::new(),
            )
            .await;
        assert!(matches!(result, Err(PrimitiveError::Escaped(_))));
    }

    #[tokio::test]
    async fn rejects_empty_patterns() {
        let dir = workspace();
        let result = FsSearch::new(dir.path().to_path_buf())
            .search(
                Path::new("."),
                &SearchQuery::literal(""),
                CancelToken::new(),
            )
            .await;
        assert!(matches!(result, Err(PrimitiveError::Failed(_))));
    }

    #[tokio::test]
    async fn observes_cancellation() {
        let dir = workspace();
        let cancel = CancelToken::new();
        cancel.cancel();
        let result = FsSearch::new(dir.path().to_path_buf())
            .search(Path::new("."), &SearchQuery::literal("needle"), cancel)
            .await;
        assert!(matches!(result, Err(PrimitiveError::Cancelled)));
    }
}
