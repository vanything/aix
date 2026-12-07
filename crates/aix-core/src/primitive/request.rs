use std::path::PathBuf;

use serde::Serialize;

use super::action::Action;
use super::capability::Capability;
use super::search::{
    DEFAULT_MAX_MATCHES_PER_FILE, DEFAULT_SEARCH_LIMIT, MAX_SEARCH_RESULTS, SearchKind, SearchMode,
};
use crate::cancel::CancelToken;

#[derive(Debug, Clone)]
pub struct ReadRequest {
    pub path: PathBuf,
    pub action: ReadAction,
    pub cancel: CancelToken,
}

impl ReadRequest {
    pub fn retrieve(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            action: ReadAction::Retrieve {
                offset: 0,
                limit: None,
                column: 0,
            },
            cancel: CancelToken::new(),
        }
    }

    pub fn window(mut self, offset: usize, limit: Option<usize>, column: usize) -> Self {
        self.action = ReadAction::Retrieve {
            offset,
            limit,
            column,
        };
        self
    }

    pub fn discover(path: impl Into<PathBuf>, query: DiscoverQuery) -> Self {
        Self {
            path: path.into(),
            action: ReadAction::Discover(query),
            cancel: CancelToken::new(),
        }
    }

    pub fn search(path: impl Into<PathBuf>, query: SearchQuery) -> Self {
        Self {
            path: path.into(),
            action: ReadAction::Search(query),
            cancel: CancelToken::new(),
        }
    }

    pub fn inspect(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            action: ReadAction::Inspect,
            cancel: CancelToken::new(),
        }
    }

    pub fn with_cancel(mut self, cancel: CancelToken) -> Self {
        self.cancel = cancel;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReadAction {
    Retrieve {
        offset: usize,
        limit: Option<usize>,
        column: usize,
    },
    Discover(DiscoverQuery),
    Search(SearchQuery),
    Inspect,
}

impl Default for ReadAction {
    fn default() -> Self {
        Self::Retrieve {
            offset: 0,
            limit: None,
            column: 0,
        }
    }
}

impl ReadAction {
    pub fn action(&self) -> Action {
        match self {
            ReadAction::Retrieve { .. } => Action::Retrieve,
            ReadAction::Discover(_) => Action::Discover,
            ReadAction::Search(_) => Action::Search,
            ReadAction::Inspect => Action::Inspect,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DiscoverQuery {
    pub pattern: String,
    pub max_depth: Option<usize>,
    pub types: Vec<String>,
    pub exclude_types: Vec<String>,
    pub no_ignore: bool,
    pub follow: bool,
    pub max_file_size: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchScope {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub types: Vec<String>,
    pub exclude_types: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchQuery {
    pub kind: SearchKind,
    pub pattern: String,
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub line_regexp: bool,
    pub smart_case: bool,
    pub invert: bool,
    pub only_matching: bool,
    pub multiline: bool,
    pub mode: SearchMode,
    pub encoding: Option<String>,
    pub scope: SearchScope,
    pub no_ignore: bool,
    pub follow: bool,
    pub max_depth: Option<usize>,
    pub max_file_size: Option<u64>,
    pub context_before: usize,
    pub context_after: usize,
    pub max_matches_per_file: usize,
    pub limit: usize,
}

impl Default for SearchQuery {
    fn default() -> Self {
        Self {
            kind: SearchKind::Text,
            pattern: String::new(),
            case_sensitive: true,
            whole_word: false,
            line_regexp: false,
            smart_case: false,
            invert: false,
            only_matching: false,
            multiline: false,
            mode: SearchMode::Matches,
            encoding: None,
            scope: SearchScope::default(),
            no_ignore: false,
            follow: false,
            max_depth: None,
            max_file_size: None,
            context_before: 0,
            context_after: 0,
            max_matches_per_file: DEFAULT_MAX_MATCHES_PER_FILE,
            limit: DEFAULT_SEARCH_LIMIT,
        }
    }
}

impl SearchQuery {
    pub fn literal(pattern: impl Into<String>) -> Self {
        Self {
            pattern: pattern.into(),
            ..Self::default()
        }
    }

    pub fn regex(pattern: impl Into<String>) -> Self {
        Self {
            kind: SearchKind::Regex,
            pattern: pattern.into(),
            ..Self::default()
        }
    }

    pub fn effective_limit(&self) -> usize {
        if self.limit == 0 {
            DEFAULT_SEARCH_LIMIT
        } else {
            self.limit.min(MAX_SEARCH_RESULTS)
        }
    }

    pub fn effective_max_matches_per_file(&self) -> usize {
        if self.max_matches_per_file == 0 {
            DEFAULT_MAX_MATCHES_PER_FILE
        } else {
            self.max_matches_per_file.min(MAX_SEARCH_RESULTS)
        }
    }
}

#[derive(Debug, Clone)]
pub struct WriteRequest {
    pub path: PathBuf,
    pub action: WriteAction,
}

impl WriteRequest {
    pub fn write(path: impl Into<PathBuf>, content: impl Into<Vec<u8>>, append: bool) -> Self {
        Self {
            path: path.into(),
            action: WriteAction::Write {
                content: content.into(),
                append,
            },
        }
    }

    pub fn replace(
        path: impl Into<PathBuf>,
        old: impl Into<String>,
        new: impl Into<String>,
    ) -> Self {
        Self {
            path: path.into(),
            action: WriteAction::Replace {
                old: old.into(),
                new: new.into(),
            },
        }
    }

    pub fn patch(path: impl Into<PathBuf>, edits: Vec<PatchEdit>) -> Self {
        Self {
            path: path.into(),
            action: WriteAction::Patch { edits },
        }
    }

    pub fn delete(path: impl Into<PathBuf>, recursive: bool) -> Self {
        Self {
            path: path.into(),
            action: WriteAction::Delete { recursive },
        }
    }

    pub fn move_to(from: impl Into<PathBuf>, to: impl Into<PathBuf>) -> Self {
        Self {
            path: to.into(),
            action: WriteAction::Move { from: from.into() },
        }
    }
}

#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum WriteAction {
    Write { content: Vec<u8>, append: bool },
    Replace { old: String, new: String },
    Patch { edits: Vec<PatchEdit> },
    Delete { recursive: bool },
    Move { from: PathBuf },
}

impl WriteAction {
    pub fn action(&self) -> Action {
        match self {
            WriteAction::Write { .. } => Action::Write,
            WriteAction::Replace { .. } => Action::Replace,
            WriteAction::Patch { .. } => Action::Patch,
            WriteAction::Delete { .. } => Action::Delete,
            WriteAction::Move { .. } => Action::Move,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchEdit {
    pub old: String,
    pub new: String,
}

#[derive(Debug, Clone, Default)]
pub struct ExecRequest {
    pub command: String,
    pub cwd: Option<PathBuf>,
    pub timeout_secs: u64,
    pub stdin: Option<Vec<u8>>,
    pub cancel: CancelToken,
}

#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum PrimitiveRequest {
    Read(ReadRequest),
    Write(WriteRequest),
    Execute(ExecRequest),
}

impl PrimitiveRequest {
    pub fn capability(&self) -> Capability {
        self.action().capability()
    }

    pub fn action(&self) -> Action {
        match self {
            PrimitiveRequest::Read(request) => request.action.action(),
            PrimitiveRequest::Write(request) => request.action.action(),
            PrimitiveRequest::Execute(_) => Action::Run,
        }
    }

    pub fn resource(&self) -> Resource {
        match self {
            PrimitiveRequest::Read(request) => Resource::Path(request.path.clone()),
            PrimitiveRequest::Write(request) => Resource::Path(request.path.clone()),
            PrimitiveRequest::Execute(request) => Resource::Command {
                command: request.command.clone(),
                cwd: request.cwd.clone(),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub enum Resource {
    Path(PathBuf),
    Command {
        command: String,
        cwd: Option<PathBuf>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_actions_map_to_their_action() {
        let cases = [
            (
                ReadRequest::retrieve("a.txt"),
                Action::Retrieve,
                Capability::Read,
            ),
            (
                ReadRequest::discover(
                    "src",
                    DiscoverQuery {
                        pattern: "*.rs".to_string(),
                        ..DiscoverQuery::default()
                    },
                ),
                Action::Discover,
                Capability::Read,
            ),
            (
                ReadRequest::search("src", SearchQuery::literal("fn")),
                Action::Search,
                Capability::Read,
            ),
            (
                ReadRequest::inspect("a.txt"),
                Action::Inspect,
                Capability::Read,
            ),
        ];
        for (request, action, capability) in cases {
            let request = PrimitiveRequest::Read(request);
            assert_eq!(request.action(), action);
            assert_eq!(request.capability(), capability);
        }
    }

    #[test]
    fn write_actions_map_to_their_action() {
        let cases = [
            (WriteRequest::write("a.txt", "x", false), Action::Write),
            (WriteRequest::replace("a.txt", "x", "y"), Action::Replace),
            (WriteRequest::patch("a.txt", vec![]), Action::Patch),
            (WriteRequest::delete("a.txt", false), Action::Delete),
            (WriteRequest::move_to("a.txt", "b.txt"), Action::Move),
        ];
        for (request, action) in cases {
            let request = PrimitiveRequest::Write(request);
            assert_eq!(request.action(), action);
            assert_eq!(request.capability(), Capability::Write);
        }
    }

    #[test]
    fn move_authorizes_the_destination() {
        let request = PrimitiveRequest::Write(WriteRequest::move_to("from.txt", "to.txt"));
        assert_eq!(request.resource(), Resource::Path(PathBuf::from("to.txt")));
    }

    #[test]
    fn execute_maps_to_run() {
        let request = PrimitiveRequest::Execute(ExecRequest {
            command: "echo hi".to_string(),
            ..ExecRequest::default()
        });
        assert_eq!(request.action(), Action::Run);
        assert_eq!(request.capability(), Capability::Execute);
    }

    #[test]
    fn window_overrides_the_retrieve_window() {
        let request = ReadRequest::retrieve("a.txt").window(3, Some(4), 5);
        assert_eq!(
            request.action,
            ReadAction::Retrieve {
                offset: 3,
                limit: Some(4),
                column: 5
            }
        );
    }

    #[test]
    fn search_limits_are_normalized() {
        assert_eq!(
            SearchQuery::literal("x").effective_limit(),
            DEFAULT_SEARCH_LIMIT
        );
        assert_eq!(
            SearchQuery {
                limit: 7,
                ..SearchQuery::default()
            }
            .effective_limit(),
            7
        );
        assert_eq!(
            SearchQuery {
                limit: usize::MAX,
                ..SearchQuery::default()
            }
            .effective_limit(),
            MAX_SEARCH_RESULTS
        );
        assert_eq!(SearchQuery::regex("a|b").kind, SearchKind::Regex);
        assert!(SearchQuery::default().case_sensitive);
        assert_eq!(SearchQuery::default().mode, SearchMode::Matches);
        assert_eq!(
            SearchQuery::default().effective_max_matches_per_file(),
            DEFAULT_MAX_MATCHES_PER_FILE
        );
        assert_eq!(
            SearchQuery {
                max_matches_per_file: 5,
                ..SearchQuery::default()
            }
            .effective_max_matches_per_file(),
            5
        );
        assert_eq!(
            SearchQuery {
                max_matches_per_file: 0,
                ..SearchQuery::default()
            }
            .effective_max_matches_per_file(),
            DEFAULT_MAX_MATCHES_PER_FILE
        );
    }
}
