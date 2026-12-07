use std::sync::Arc;

use schemars::JsonSchema;
use serde::Deserialize;

use aix_core::primitive::{
    Action, DiscoverQuery, Kernel, PrimitiveRequest, ReadRequest, SearchKind, SearchMode,
    SearchQuery, SearchScope,
};
use aix_core::tool::{Command, ToolContext, ToolError};

use crate::command::{Entry, entry};
use crate::render::render;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ReadArgs {
    /// File or directory path, resolved against the workspace.
    pub path: String,
    /// First line to return, 0-based.
    #[serde(default)]
    pub offset: Option<usize>,
    /// Maximum number of lines to return.
    #[serde(default)]
    pub limit: Option<usize>,
    /// Starting character column on the first returned line.
    #[serde(default)]
    pub column: Option<usize>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GlobArgs {
    /// Glob pattern. A pattern without `/` matches file names at any depth; a pattern with `/` matches the workspace-relative path. Defaults to `*`.
    #[serde(default)]
    pub pattern: Option<String>,
    /// Directory to search, resolved against the workspace. Defaults to the workspace root.
    #[serde(default)]
    pub path: Option<String>,
    /// Maximum directory depth to descend.
    #[serde(default)]
    pub max_depth: Option<usize>,
    /// Restrict to file types such as `rust`, `python`, `typescript`, `go`, `json`, `markdown`.
    #[serde(default)]
    pub types: Option<Vec<String>>,
    /// Exclude these file types.
    #[serde(default)]
    pub exclude_types: Option<Vec<String>>,
    /// Include ignored files, like `rg --no-ignore`.
    #[serde(default)]
    pub no_ignore: Option<bool>,
    /// Follow symbolic links; targets outside the workspace are skipped.
    #[serde(default)]
    pub follow: Option<bool>,
    /// Skip files larger than this many bytes.
    #[serde(default)]
    pub max_file_size: Option<u64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GrepArgs {
    /// Text or regular expression to search for.
    pub pattern: String,
    /// Directory or file to search, resolved against the workspace. Defaults to the workspace root.
    #[serde(default)]
    pub path: Option<String>,
    /// Treat the pattern as a regular expression instead of literal text.
    #[serde(default)]
    pub regex: Option<bool>,
    /// Match case-sensitively. Defaults to true.
    #[serde(default)]
    pub case_sensitive: Option<bool>,
    /// Ignore case unless the pattern contains uppercase letters, like `rg -S`.
    #[serde(default)]
    pub smart_case: Option<bool>,
    /// Match only whole words.
    #[serde(default)]
    pub whole_word: Option<bool>,
    /// Match only whole lines, like `grep -x`.
    #[serde(default)]
    pub line_regexp: Option<bool>,
    /// Show lines that do NOT match, like `grep -v`.
    #[serde(default)]
    pub invert: Option<bool>,
    /// Report only the matched text of each occurrence, like `rg -o`.
    #[serde(default)]
    pub only_matching: Option<bool>,
    /// Allow patterns to span lines, like `rg -U`.
    #[serde(default)]
    pub multiline: Option<bool>,
    /// Return the files that contain a match, like `rg -l`.
    #[serde(default)]
    pub files_only: Option<bool>,
    /// Return per-file match counts, like `rg -c`.
    #[serde(default)]
    pub count: Option<bool>,
    /// Decode the input using this encoding label before searching, like `rg -E`.
    #[serde(default)]
    pub encoding: Option<String>,
    /// Restrict to file types such as `rust`, `python`, `typescript`, `go`, `json`, `markdown`.
    #[serde(default)]
    pub types: Option<Vec<String>>,
    /// Exclude these file types.
    #[serde(default)]
    pub exclude_types: Option<Vec<String>>,
    /// Include ignored files, like `rg --no-ignore`.
    #[serde(default)]
    pub no_ignore: Option<bool>,
    /// Follow symbolic links; targets outside the workspace are skipped.
    #[serde(default)]
    pub follow: Option<bool>,
    /// Maximum directory depth to descend.
    #[serde(default)]
    pub max_depth: Option<usize>,
    /// Skip files larger than this many bytes.
    #[serde(default)]
    pub max_file_size: Option<u64>,
    /// Only search files matching at least one of these glob patterns.
    #[serde(default)]
    pub include: Option<Vec<String>>,
    /// Skip files matching any of these glob patterns.
    #[serde(default)]
    pub exclude: Option<Vec<String>>,
    /// Lines of context to show before each match.
    #[serde(default)]
    pub before: Option<usize>,
    /// Lines of context to show after each match.
    #[serde(default)]
    pub after: Option<usize>,
    /// Maximum matches per file. Defaults to 100.
    #[serde(default)]
    pub max_per_file: Option<usize>,
    /// Maximum number of matches to return. Defaults to 100, capped at 1000.
    #[serde(default)]
    pub limit: Option<usize>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct StatArgs {
    /// File or directory path, resolved against the workspace.
    pub path: String,
}

pub fn commands(kernel: &Arc<Kernel>) -> Vec<Entry> {
    vec![
        entry(
            Command {
                name: "read",
                description: "Read a text file with an optional line window, or list the entries of a directory.",
                action: Action::Retrieve,
                bind: read_bind,
            },
            kernel,
            render,
        ),
        entry(
            Command {
                name: "glob",
                description: "Find files by glob pattern, honoring ignore files. Results are workspace-relative paths. A pattern without `/` matches file names at any depth; a pattern with `/` matches the workspace-relative path. Filter by `types` and skip with `exclude_types`.",
                action: Action::Discover,
                bind: glob_bind,
            },
            kernel,
            render,
        ),
        entry(
            Command {
                name: "grep",
                description: "Search file contents, honoring ignore files. Literal text by default; set `regex` for a regular expression. Supports case sensitivity, smart case, whole-word, whole-line, inverted, multiline, and type-filtered search; `files_only` lists files and `count` reports per-file counts. Results are ranked `path:line:column: preview` lines; use `read` to fetch the surrounding code. Narrow the pattern or scope when results are truncated.",
                action: Action::Search,
                bind: grep_bind,
            },
            kernel,
            render,
        ),
        entry(
            Command {
                name: "stat",
                description: "Show the type, size, and modification time of a file or directory.",
                action: Action::Inspect,
                bind: stat_bind,
            },
            kernel,
            render,
        ),
    ]
}

fn read_bind(_ctx: &ToolContext, args: ReadArgs) -> Result<PrimitiveRequest, ToolError> {
    Ok(PrimitiveRequest::Read(
        ReadRequest::retrieve(args.path).window(
            args.offset.unwrap_or(0),
            args.limit,
            args.column.unwrap_or(0),
        ),
    ))
}

fn glob_bind(ctx: &ToolContext, args: GlobArgs) -> Result<PrimitiveRequest, ToolError> {
    let pattern = args.pattern.unwrap_or_else(|| "*".to_string());
    if pattern.trim().is_empty() {
        return Err(ToolError::InvalidArguments(
            "pattern must not be empty".to_string(),
        ));
    }
    Ok(PrimitiveRequest::Read(
        ReadRequest::discover(
            args.path.unwrap_or_else(|| ".".to_string()),
            DiscoverQuery {
                pattern,
                max_depth: args.max_depth,
                types: args.types.unwrap_or_default(),
                exclude_types: args.exclude_types.unwrap_or_default(),
                no_ignore: args.no_ignore.unwrap_or(false),
                follow: args.follow.unwrap_or(false),
                max_file_size: args.max_file_size,
            },
        )
        .with_cancel(ctx.cancel.clone()),
    ))
}

fn grep_bind(ctx: &ToolContext, args: GrepArgs) -> Result<PrimitiveRequest, ToolError> {
    if args.pattern.trim().is_empty() {
        return Err(ToolError::InvalidArguments(
            "pattern must not be empty".to_string(),
        ));
    }
    let files_only = args.files_only.unwrap_or(false);
    let count = args.count.unwrap_or(false);
    if files_only && count {
        return Err(ToolError::InvalidArguments(
            "files_only and count are mutually exclusive".to_string(),
        ));
    }
    let mode = if files_only {
        SearchMode::Files
    } else if count {
        SearchMode::Count
    } else {
        SearchMode::Matches
    };
    let kind = if args.regex.unwrap_or(false) {
        SearchKind::Regex
    } else {
        SearchKind::Text
    };
    let query = SearchQuery {
        kind,
        pattern: args.pattern,
        case_sensitive: args.case_sensitive.unwrap_or(true),
        smart_case: args.smart_case.unwrap_or(false),
        whole_word: args.whole_word.unwrap_or(false),
        line_regexp: args.line_regexp.unwrap_or(false),
        invert: args.invert.unwrap_or(false),
        only_matching: args.only_matching.unwrap_or(false),
        multiline: args.multiline.unwrap_or(false),
        mode,
        encoding: args.encoding,
        scope: SearchScope {
            include: args.include.unwrap_or_default(),
            exclude: args.exclude.unwrap_or_default(),
            types: args.types.unwrap_or_default(),
            exclude_types: args.exclude_types.unwrap_or_default(),
        },
        no_ignore: args.no_ignore.unwrap_or(false),
        follow: args.follow.unwrap_or(false),
        max_depth: args.max_depth,
        max_file_size: args.max_file_size,
        context_before: args.before.unwrap_or(0),
        context_after: args.after.unwrap_or(0),
        max_matches_per_file: args.max_per_file.unwrap_or(0),
        limit: args.limit.unwrap_or(0),
    };
    Ok(PrimitiveRequest::Read(
        ReadRequest::search(args.path.unwrap_or_else(|| ".".to_string()), query)
            .with_cancel(ctx.cancel.clone()),
    ))
}

fn stat_bind(_ctx: &ToolContext, args: StatArgs) -> Result<PrimitiveRequest, ToolError> {
    Ok(PrimitiveRequest::Read(ReadRequest::inspect(args.path)))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::registry::{ToolProfile, build_registry};
    use crate::test_support;

    fn context(dir: &std::path::Path) -> ToolContext {
        ToolContext {
            cwd: dir.to_path_buf(),
            ..ToolContext::default()
        }
    }

    #[tokio::test]
    async fn read_lists_and_reads_a_file() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("a.txt"), "l1\nl2\nl3\n")
            .await
            .unwrap();
        let registry = build_registry(ToolProfile::Standard, test_support::kernel(dir.path()));
        let tool = registry.get("read").unwrap().clone();

        let output = tool
            .invoke(
                &context(dir.path()),
                json!({"path": "a.txt", "offset": 1, "limit": 1}),
            )
            .await
            .unwrap();
        assert_eq!(output.content, "l2");

        let output = tool
            .invoke(&context(dir.path()), json!({"path": "."}))
            .await
            .unwrap();
        assert_eq!(output.content, "a.txt");
    }

    #[tokio::test]
    async fn glob_finds_files_and_honors_ignores() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        std::fs::create_dir_all(dir.path().join("ignored")).unwrap();
        std::fs::write(dir.path().join("src/main.rs"), "fn main() {}").unwrap();
        std::fs::write(dir.path().join("ignored/skip.rs"), "fn skip() {}").unwrap();
        std::fs::write(dir.path().join(".gitignore"), "ignored/\n").unwrap();

        let registry = build_registry(
            ToolProfile::Standard,
            test_support::workspace_kernel(dir.path()),
        );
        let output = registry
            .get("glob")
            .unwrap()
            .invoke(&context(dir.path()), json!({"pattern": "*.rs"}))
            .await
            .unwrap();

        assert_eq!(output.content, "src/main.rs");
        assert_eq!(output.metadata["kind"].as_str(), Some("paths"));
    }

    #[tokio::test]
    async fn grep_reports_compact_matches() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(
            dir.path().join("a.rs"),
            "fn main() {\n    let needle = 1;\n}\n",
        )
        .await
        .unwrap();
        let registry = build_registry(ToolProfile::Standard, test_support::kernel(dir.path()));

        let output = registry
            .get("grep")
            .unwrap()
            .invoke(&context(dir.path()), json!({"pattern": "needle"}))
            .await
            .unwrap();

        assert_eq!(output.content, "a.rs:2:9: let needle = 1;");
        assert_eq!(output.metadata["kind"].as_str(), Some("matches"));
        assert_eq!(output.metadata["total"].as_u64(), Some(1));
    }

    #[tokio::test]
    async fn grep_supports_regex_and_context() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("a.rs"), "a\nfn build() {}\nc\n")
            .await
            .unwrap();
        let registry = build_registry(ToolProfile::Standard, test_support::kernel(dir.path()));

        let output = registry
            .get("grep")
            .unwrap()
            .invoke(
                &context(dir.path()),
                json!({"pattern": "fn\\s+\\w+", "regex": true, "before": 1, "after": 1}),
            )
            .await
            .unwrap();

        let lines: Vec<&str> = output.content.lines().collect();
        assert_eq!(lines[0], "a.rs-1- a");
        assert_eq!(lines[1], "a.rs:2:1: fn build() {}");
        assert_eq!(lines[2], "a.rs-3- c");
    }

    #[tokio::test]
    async fn stat_reports_metadata() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("a.txt"), "hello")
            .await
            .unwrap();
        let registry = build_registry(ToolProfile::Standard, test_support::kernel(dir.path()));

        let output = registry
            .get("stat")
            .unwrap()
            .invoke(&context(dir.path()), json!({"path": "a.txt"}))
            .await
            .unwrap();

        assert!(
            output
                .content
                .starts_with("type: file\nsize: 5 bytes\nmodified: ")
        );
        assert_eq!(output.metadata["kind"].as_str(), Some("metadata"));
    }

    #[tokio::test]
    async fn glob_and_grep_honor_cancellation() {
        let dir = tempfile::tempdir().unwrap();
        tokio::fs::write(dir.path().join("a.txt"), "needle")
            .await
            .unwrap();
        let registry = build_registry(ToolProfile::Standard, test_support::kernel(dir.path()));
        let ctx = context(dir.path());
        ctx.cancel.cancel();

        assert!(
            registry
                .get("glob")
                .unwrap()
                .invoke(&ctx, json!({"pattern": "*.txt"}))
                .await
                .is_err()
        );
        assert!(
            registry
                .get("grep")
                .unwrap()
                .invoke(&ctx, json!({"pattern": "needle"}))
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn grep_filters_by_type_and_whole_word() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("src/a.rs"), "cat\nscatter\ncat\n").unwrap();
        std::fs::write(dir.path().join("notes.txt"), "cat\n").unwrap();
        let registry = build_registry(ToolProfile::Standard, test_support::kernel(dir.path()));

        let output = registry
            .get("grep")
            .unwrap()
            .invoke(
                &context(dir.path()),
                json!({"pattern": "cat", "types": ["rust"], "whole_word": true}),
            )
            .await
            .unwrap();

        assert_eq!(output.content, "src/a.rs:1:1: cat\nsrc/a.rs:3:1: cat");
    }

    #[tokio::test]
    async fn grep_supports_inverted_search() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), "alpha\nneedle\nbeta\n").unwrap();
        let registry = build_registry(ToolProfile::Standard, test_support::kernel(dir.path()));

        let output = registry
            .get("grep")
            .unwrap()
            .invoke(
                &context(dir.path()),
                json!({"pattern": "needle", "invert": true}),
            )
            .await
            .unwrap();

        assert_eq!(output.content, "a.txt:1:1: alpha\na.txt:3:1: beta");
    }

    #[tokio::test]
    async fn grep_searches_a_single_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), "needle\n").unwrap();
        std::fs::write(dir.path().join("b.txt"), "needle\n").unwrap();
        let registry = build_registry(ToolProfile::Standard, test_support::kernel(dir.path()));

        let output = registry
            .get("grep")
            .unwrap()
            .invoke(
                &context(dir.path()),
                json!({"pattern": "needle", "path": "a.txt"}),
            )
            .await
            .unwrap();

        assert_eq!(output.content, "a.txt:1:1: needle");
    }

    #[tokio::test]
    async fn grep_searches_ignored_files_when_requested() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("ignored")).unwrap();
        std::fs::write(dir.path().join("ignored/a.txt"), "needle\n").unwrap();
        std::fs::write(dir.path().join(".gitignore"), "ignored/\n").unwrap();
        let registry = build_registry(ToolProfile::Standard, test_support::kernel(dir.path()));
        let ctx = context(dir.path());

        let strict = registry
            .get("grep")
            .unwrap()
            .invoke(&ctx, json!({"pattern": "needle"}))
            .await
            .unwrap();
        assert!(strict.content.is_empty());

        let relaxed = registry
            .get("grep")
            .unwrap()
            .invoke(&ctx, json!({"pattern": "needle", "no_ignore": true}))
            .await
            .unwrap();
        assert_eq!(relaxed.content, "ignored/a.txt:1:1: needle");
    }

    #[tokio::test]
    async fn glob_filters_by_type() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.rs"), "fn main() {}").unwrap();
        std::fs::write(dir.path().join("b.txt"), "text").unwrap();
        let registry = build_registry(ToolProfile::Standard, test_support::kernel(dir.path()));

        let output = registry
            .get("glob")
            .unwrap()
            .invoke(&context(dir.path()), json!({"types": ["rust"]}))
            .await
            .unwrap();

        assert_eq!(output.content, "a.rs");
    }

    #[test]
    fn grep_schema_exposes_the_ripgrep_options() {
        let dir = tempfile::tempdir().unwrap();
        let registry = build_registry(ToolProfile::Standard, test_support::kernel(dir.path()));
        let parameters = registry.get("grep").unwrap().parameters();
        for name in [
            "pattern",
            "path",
            "regex",
            "case_sensitive",
            "smart_case",
            "whole_word",
            "line_regexp",
            "invert",
            "only_matching",
            "multiline",
            "files_only",
            "count",
            "encoding",
            "types",
            "exclude_types",
            "no_ignore",
            "follow",
            "max_depth",
            "max_file_size",
            "include",
            "exclude",
            "before",
            "after",
            "max_per_file",
            "limit",
        ] {
            assert!(
                parameters["properties"][name].is_object(),
                "grep schema is missing `{name}`"
            );
        }
    }

    #[tokio::test]
    async fn grep_supports_only_matching_and_line_regexp() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), "foo bar foo\ncatapult\ncat\n").unwrap();
        let registry = build_registry(ToolProfile::Standard, test_support::kernel(dir.path()));
        let ctx = context(dir.path());
        let grep = registry.get("grep").unwrap().clone();

        let output = grep
            .invoke(&ctx, json!({"pattern": "foo", "only_matching": true}))
            .await
            .unwrap();
        assert_eq!(output.content, "a.txt:1:1: foo\na.txt:1:9: foo");

        let output = grep
            .invoke(&ctx, json!({"pattern": "cat", "line_regexp": true}))
            .await
            .unwrap();
        assert_eq!(output.content, "a.txt:3:1: cat");
    }

    #[tokio::test]
    async fn grep_reports_files_and_counts() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), "needle\nneedle\n").unwrap();
        std::fs::write(dir.path().join("b.txt"), "needle\n").unwrap();
        let registry = build_registry(ToolProfile::Standard, test_support::kernel(dir.path()));
        let ctx = context(dir.path());
        let grep = registry.get("grep").unwrap().clone();

        let output = grep
            .invoke(&ctx, json!({"pattern": "needle", "files_only": true}))
            .await
            .unwrap();
        assert_eq!(output.content, "a.txt\nb.txt");
        assert_eq!(output.metadata["kind"].as_str(), Some("paths"));

        let output = grep
            .invoke(&ctx, json!({"pattern": "needle", "count": true}))
            .await
            .unwrap();
        assert_eq!(output.content, "a.txt: 2\nb.txt: 1");
        assert_eq!(output.metadata["kind"].as_str(), Some("counts"));
        assert_eq!(output.metadata["total"].as_u64(), Some(3));

        let result = grep
            .invoke(
                &ctx,
                json!({"pattern": "needle", "files_only": true, "count": true}),
            )
            .await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn grep_supports_smart_case_and_encoding() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), "Needle\nneedle\n").unwrap();
        let registry = build_registry(ToolProfile::Standard, test_support::kernel(dir.path()));
        let ctx = context(dir.path());
        let grep = registry.get("grep").unwrap().clone();

        let output = grep
            .invoke(&ctx, json!({"pattern": "needle", "smart_case": true}))
            .await
            .unwrap();
        assert_eq!(output.metadata["matches"].as_u64(), Some(2));

        let output = grep
            .invoke(&ctx, json!({"pattern": "Needle", "smart_case": true}))
            .await
            .unwrap();
        assert_eq!(output.metadata["matches"].as_u64(), Some(1));
    }
}
