use std::path::PathBuf;
use std::time::SystemTime;

#[derive(Debug, Clone)]
pub struct DirEntry {
    pub name: String,
    pub is_dir: bool,
}

#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum ReadOutput {
    Text {
        content: String,
        truncated: bool,
    },
    Directory {
        entries: Vec<DirEntry>,
    },
    Paths {
        paths: Vec<PathBuf>,
        truncated: bool,
    },
    Matches {
        matches: Vec<SearchMatch>,
        total: usize,
        truncated: bool,
    },
    Counts {
        counts: Vec<FileCount>,
        total: usize,
        truncated: bool,
    },
    Metadata(PathMetadata),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchMatch {
    pub path: PathBuf,
    pub line: usize,
    pub column: usize,
    pub preview: String,
    pub before: Vec<ContextLine>,
    pub after: Vec<ContextLine>,
    pub score: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileCount {
    pub path: PathBuf,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextLine {
    pub line: usize,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PathKind {
    File,
    Directory,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathMetadata {
    pub kind: PathKind,
    pub size: Option<u64>,
    pub modified: Option<SystemTime>,
}

#[derive(Debug, Clone)]
pub struct WriteOutput {
    pub bytes_written: usize,
    pub edits_applied: usize,
}

#[derive(Debug, Clone)]
pub struct ExecOutput {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub stdout_truncated: bool,
    pub stderr_truncated: bool,
}

#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum PrimitiveOutput {
    Read(ReadOutput),
    Write(WriteOutput),
    Execute(ExecOutput),
}
