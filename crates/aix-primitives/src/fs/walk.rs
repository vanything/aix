use std::path::Path;

use ignore::{DirEntry, WalkBuilder, WalkState};

pub const IGNORED_DIRECTORY: &str = ".git";

#[derive(Debug, Clone, Copy, Default)]
pub struct WalkOptions {
    pub no_ignore: bool,
    pub follow: bool,
    pub max_depth: Option<usize>,
    pub max_file_size: Option<u64>,
}

pub fn builder(root: &Path, options: &WalkOptions) -> WalkBuilder {
    let mut builder = WalkBuilder::new(root);
    if options.no_ignore {
        builder.standard_filters(false);
    }
    builder
        .hidden(false)
        .require_git(false)
        .follow_links(options.follow)
        .max_filesize(options.max_file_size);
    if let Some(depth) = options.max_depth {
        builder.max_depth(Some(depth));
    }
    builder
}

pub fn skip_directory(entry: &DirEntry) -> WalkState {
    if entry.depth() > 0 && entry.file_name() == IGNORED_DIRECTORY {
        WalkState::Skip
    } else {
        WalkState::Continue
    }
}

pub fn relative(path: &Path, root: &Path) -> Option<String> {
    path.strip_prefix(root)
        .ok()
        .map(|path| path.to_string_lossy().replace('\\', "/"))
}

pub fn within_workspace(path: &Path, workspace: &Path) -> bool {
    std::fs::canonicalize(path)
        .map(|target| target.starts_with(workspace))
        .unwrap_or(false)
}
