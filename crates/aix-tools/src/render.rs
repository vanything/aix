use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::json;

use aix_core::primitive::{
    Action, ExecOutput, MAX_SEARCH_RESULTS, PathKind, PathMetadata, PrimitiveOutput, ReadOutput,
    Resource, SearchMatch, WriteOutput,
};
use aix_core::tool::ToolOutput;

pub fn render(action: Action, resource: &Resource, output: &PrimitiveOutput) -> ToolOutput {
    match output {
        PrimitiveOutput::Read(output) => render_read(output),
        PrimitiveOutput::Write(output) => render_write(action, resource, output),
        PrimitiveOutput::Execute(output) => render_exec(output),
        _ => ToolOutput::error("unexpected primitive output"),
    }
}

fn render_read(output: &ReadOutput) -> ToolOutput {
    match output {
        ReadOutput::Text { content, truncated } => {
            if *truncated {
                ToolOutput::ok(format!("{content}\n[truncated]"))
                    .with_metadata(json!({"kind": "text", "truncated": true}))
            } else {
                ToolOutput::ok(content.clone())
                    .with_metadata(json!({"kind": "text", "truncated": false}))
            }
        }
        ReadOutput::Directory { entries } => ToolOutput::ok(
            entries
                .iter()
                .map(|entry| entry.name.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
        )
        .with_metadata(json!({"kind": "directory", "entries": entries.len()})),
        ReadOutput::Paths { paths, truncated } => {
            let mut lines: Vec<String> = paths
                .iter()
                .map(|path| path.to_string_lossy().replace('\\', "/"))
                .collect();
            if *truncated {
                lines.push("[truncated: narrow the pattern to see more paths]".to_string());
            }
            ToolOutput::ok(lines.join("\n")).with_metadata(json!({
                "kind": "paths",
                "matches": paths.len(),
                "truncated": truncated,
            }))
        }
        ReadOutput::Matches {
            matches,
            total,
            truncated,
        } => ToolOutput::ok(render_matches(matches, *total, *truncated)).with_metadata(json!({
            "kind": "matches",
            "matches": matches.len(),
            "total": total,
            "truncated": truncated,
        })),
        ReadOutput::Counts {
            counts,
            total,
            truncated,
        } => {
            let mut lines: Vec<String> = counts
                .iter()
                .map(|item| {
                    format!(
                        "{}: {}",
                        item.path.to_string_lossy().replace('\\', "/"),
                        item.count
                    )
                })
                .collect();
            if *truncated {
                lines.push("[truncated: counts may be incomplete]".to_string());
            }
            ToolOutput::ok(lines.join("\n")).with_metadata(json!({
                "kind": "counts",
                "files": counts.len(),
                "total": total,
                "truncated": truncated,
            }))
        }
        ReadOutput::Metadata(metadata) => {
            let modified_unix = metadata
                .modified
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs());
            ToolOutput::ok(render_metadata(metadata)).with_metadata(json!({
                "kind": "metadata",
                "path_kind": kind_name(metadata.kind),
                "size": metadata.size,
                "modified_unix": modified_unix,
            }))
        }
        _ => ToolOutput::error("unexpected read output"),
    }
}

fn render_matches(matches: &[SearchMatch], total: usize, truncated: bool) -> String {
    let with_context = matches
        .iter()
        .any(|item| !item.before.is_empty() || !item.after.is_empty());
    let mut lines: Vec<String> = Vec::new();
    let mut last: Option<(String, usize)> = None;

    for item in matches {
        let path = item.path.to_string_lossy().replace('\\', "/");
        let start = item
            .before
            .first()
            .map(|line| line.line)
            .unwrap_or(item.line);
        if with_context
            && let Some((last_path, last_line)) = &last
            && last_path == &path
            && start > last_line + 1
        {
            lines.push("--".to_string());
        }
        for line in &item.before {
            lines.push(format!("{path}-{}- {}", line.line, line.text));
        }
        lines.push(format!(
            "{path}:{}:{}: {}",
            item.line, item.column, item.preview
        ));
        for line in &item.after {
            lines.push(format!("{path}-{}- {}", line.line, line.text));
        }
        let end = item.after.last().map(|line| line.line).unwrap_or(item.line);
        last = Some((path, end));
    }

    if truncated {
        let at_least = if total >= MAX_SEARCH_RESULTS { "+" } else { "" };
        lines.push(format!(
            "[showing {} of {total}{at_least} matches; narrow the pattern or scope, or raise limit]",
            matches.len()
        ));
    }

    lines.join("\n")
}

fn render_metadata(metadata: &PathMetadata) -> String {
    let mut lines = vec![format!("type: {}", kind_name(metadata.kind))];
    if let Some(size) = metadata.size {
        lines.push(format!("size: {size} bytes"));
    }
    if let Some(modified) = metadata.modified {
        lines.push(format!("modified: {}", format_time(modified)));
    }
    lines.join("\n")
}

fn kind_name(kind: PathKind) -> &'static str {
    match kind {
        PathKind::File => "file",
        PathKind::Directory => "directory",
        _ => "other",
    }
}

pub fn format_time(time: SystemTime) -> String {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let days = (seconds / 86_400) as i64;
    let remaining = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        remaining / 3600,
        remaining / 60 % 60,
        remaining % 60
    )
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

fn render_write(action: Action, resource: &Resource, output: &WriteOutput) -> ToolOutput {
    let path = match resource {
        Resource::Path(path) => path.display().to_string(),
        _ => String::new(),
    };
    let (content, metadata) = match action {
        Action::Delete => (format!("deleted {path}"), json!({"path": path})),
        Action::Move => (format!("moved to {path}"), json!({"path": path})),
        Action::Replace => (
            format!("edited {path}"),
            json!({"path": path, "edits": 1, "bytes_written": output.bytes_written}),
        ),
        Action::Patch => (
            format!("applied {} edits to {path}", output.edits_applied),
            json!({"path": path, "edits": output.edits_applied, "bytes_written": output.bytes_written}),
        ),
        _ => (
            format!("wrote {} bytes to {path}", output.bytes_written),
            json!({"path": path, "bytes_written": output.bytes_written}),
        ),
    };
    ToolOutput::ok(content).with_metadata(metadata)
}

fn render_exec(output: &ExecOutput) -> ToolOutput {
    let mut content = output.stdout.clone();
    if output.stdout_truncated {
        content.push_str("\n[stdout truncated]");
    }
    if !output.stderr.is_empty() {
        content.push_str("\n[stderr]\n");
        content.push_str(&output.stderr);
        if output.stderr_truncated {
            content.push_str("\n[stderr truncated]");
        }
    }
    content.push_str(&format!("\n[exit] {}", output.exit_code.unwrap_or(-1)));

    ToolOutput {
        content,
        is_error: output.exit_code != Some(0),
        metadata: json!({
            "exit_code": output.exit_code,
            "stdout_truncated": output.stdout_truncated,
            "stderr_truncated": output.stderr_truncated,
        }),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use aix_core::primitive::{ContextLine, FileCount, PathKind};
    use serde_json::Value;

    fn item(path: &str, line: usize, preview: &str) -> SearchMatch {
        SearchMatch {
            path: path.into(),
            line,
            column: 1,
            preview: preview.to_string(),
            before: Vec::new(),
            after: Vec::new(),
            score: 0,
        }
    }

    fn context_line(line: usize, text: &str) -> ContextLine {
        ContextLine {
            line,
            text: text.to_string(),
        }
    }

    fn matches_output(matches: Vec<SearchMatch>, total: usize, truncated: bool) -> ToolOutput {
        render(
            Action::Search,
            &Resource::Path("src".into()),
            &PrimitiveOutput::Read(ReadOutput::Matches {
                matches,
                total,
                truncated,
            }),
        )
    }

    #[test]
    fn renders_compact_matches() {
        let output = matches_output(
            vec![item("a.rs", 1, "fn a() {}"), item("b.rs", 2, "b")],
            2,
            false,
        );
        assert_eq!(output.content, "a.rs:1:1: fn a() {}\nb.rs:2:1: b");
        assert_eq!(output.metadata["kind"].as_str(), Some("matches"));
        assert_eq!(output.metadata["total"].as_u64(), Some(2));
    }

    #[test]
    fn renders_context_and_gaps() {
        let mut first = item("a.rs", 3, "needle");
        first.before = vec![context_line(2, "b")];
        first.after = vec![context_line(4, "d")];
        let mut second = item("a.rs", 20, "needle");
        second.before = vec![context_line(19, "x")];
        let output = matches_output(vec![first, second], 2, false);
        assert_eq!(
            output.content,
            "a.rs-2- b\na.rs:3:1: needle\na.rs-4- d\n--\na.rs-19- x\na.rs:20:1: needle"
        );
    }

    #[test]
    fn renders_truncation_footers() {
        let limited = matches_output(vec![item("a.rs", 1, "x")], 250, true);
        assert!(
            limited.content.ends_with(
                "[showing 1 of 250 matches; narrow the pattern or scope, or raise limit]"
            )
        );

        let capped = matches_output(vec![item("a.rs", 1, "x")], MAX_SEARCH_RESULTS, true);
        assert!(capped.content.contains("of 1000+ matches"));
    }

    #[test]
    fn renders_paths_and_directories() {
        let paths = render(
            Action::Discover,
            &Resource::Path(".".into()),
            &PrimitiveOutput::Read(ReadOutput::Paths {
                paths: vec!["src/a.rs".into(), "src/b.rs".into()],
                truncated: false,
            }),
        );
        assert_eq!(paths.content, "src/a.rs\nsrc/b.rs");

        let truncated = render(
            Action::Discover,
            &Resource::Path(".".into()),
            &PrimitiveOutput::Read(ReadOutput::Paths {
                paths: vec!["src/a.rs".into()],
                truncated: true,
            }),
        );
        assert!(
            truncated
                .content
                .ends_with("[truncated: narrow the pattern to see more paths]")
        );
    }

    #[test]
    fn renders_counts() {
        let output = render(
            Action::Search,
            &Resource::Path("src".into()),
            &PrimitiveOutput::Read(ReadOutput::Counts {
                counts: vec![
                    FileCount {
                        path: "src/a.rs".into(),
                        count: 3,
                    },
                    FileCount {
                        path: "src/b.rs".into(),
                        count: 1,
                    },
                ],
                total: 4,
                truncated: false,
            }),
        );
        assert_eq!(output.content, "src/a.rs: 3\nsrc/b.rs: 1");
        assert_eq!(output.metadata["kind"].as_str(), Some("counts"));
        assert_eq!(output.metadata["total"].as_u64(), Some(4));
    }

    #[test]
    fn renders_metadata() {
        let metadata = PathMetadata {
            kind: PathKind::File,
            size: Some(12),
            modified: Some(UNIX_EPOCH + Duration::from_secs(1_796_601_600)),
        };
        let output = render(
            Action::Inspect,
            &Resource::Path("a.txt".into()),
            &PrimitiveOutput::Read(ReadOutput::Metadata(metadata)),
        );
        assert_eq!(
            output.content,
            "type: file\nsize: 12 bytes\nmodified: 2026-12-07T00:00:00Z"
        );
        assert_eq!(output.metadata["kind"].as_str(), Some("metadata"));
        assert_eq!(output.metadata["path_kind"].as_str(), Some("file"));
        assert_eq!(output.metadata["size"].as_u64(), Some(12));
        assert_eq!(
            output.metadata["modified_unix"].as_u64(),
            Some(1_796_601_600)
        );
    }

    #[test]
    fn formats_known_timestamps() {
        assert_eq!(
            format_time(UNIX_EPOCH + Duration::from_secs(1_767_225_600)),
            "2026-01-01T00:00:00Z"
        );
        assert_eq!(
            format_time(UNIX_EPOCH + Duration::from_secs(951_782_400)),
            "2000-02-29T00:00:00Z"
        );
    }

    #[test]
    fn renders_write_summaries() {
        let path = Resource::Path("src/a.rs".into());
        let written = render(
            Action::Write,
            &path,
            &PrimitiveOutput::Write(WriteOutput {
                bytes_written: 5,
                edits_applied: 0,
            }),
        );
        assert_eq!(written.content, "wrote 5 bytes to src/a.rs");
        assert_eq!(written.metadata["bytes_written"].as_u64(), Some(5));

        let edited = render(
            Action::Replace,
            &path,
            &PrimitiveOutput::Write(WriteOutput {
                bytes_written: 5,
                edits_applied: 1,
            }),
        );
        assert_eq!(edited.content, "edited src/a.rs");

        let patched = render(
            Action::Patch,
            &path,
            &PrimitiveOutput::Write(WriteOutput {
                bytes_written: 5,
                edits_applied: 3,
            }),
        );
        assert_eq!(patched.content, "applied 3 edits to src/a.rs");
        assert_eq!(patched.metadata["edits"].as_u64(), Some(3));

        let deleted = render(
            Action::Delete,
            &path,
            &PrimitiveOutput::Write(WriteOutput {
                bytes_written: 0,
                edits_applied: 0,
            }),
        );
        assert_eq!(deleted.content, "deleted src/a.rs");

        let moved = render(
            Action::Move,
            &path,
            &PrimitiveOutput::Write(WriteOutput {
                bytes_written: 0,
                edits_applied: 0,
            }),
        );
        assert_eq!(moved.content, "moved to src/a.rs");
    }

    #[test]
    fn renders_exec_output() {
        let output = render(
            Action::Run,
            &Resource::Command {
                command: "false".to_string(),
                cwd: None,
            },
            &PrimitiveOutput::Execute(ExecOutput {
                stdout: "out".to_string(),
                stderr: "err".to_string(),
                exit_code: Some(1),
                stdout_truncated: true,
                stderr_truncated: false,
            }),
        );
        assert_eq!(
            output.content,
            "out\n[stdout truncated]\n[stderr]\nerr\n[exit] 1"
        );
        assert!(output.is_error);
        assert_eq!(output.metadata["exit_code"], Value::from(1));
    }
}
